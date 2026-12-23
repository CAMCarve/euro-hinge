//! SolidCraft's "CAMCarve Euro Hinge" plugin: a dialog of cabinet-door and Euro-hinge
//! sizes that builds the doors — parametric panels with the hinge-cup pockets and screw
//! holes already cut. Every parameter and feature it makes is prefixed `EH_`; a re-run
//! removes the last run's first, so the design stays clean however often it is run. With
//! the toolpaths on — as the gadget's milling options are — the circles are also drawn as
//! sketches and written into the design as routing toolpaths, by the design's own routing
//! commands: drawn, timed, and editable from the Routing tab like one made from its own form.
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo))]

wit_bindgen::generate!({ world: "eurohinge", path: "wit/plugin.wit" });

use craft::plugin::commands;
use craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
use serde_json::{Value, json};
use std::cell::Cell;

mod form;
mod generator;
mod materials;
mod own_bits;
mod routing;

use materials::Material;
use own_bits::BitPlan;

struct Plugin;

/// The job's machine, as `routing.list` gives it; empty when it names none.
fn machine_of(list: &Value) -> &str {
    list["machine_name"].as_str().map(str::trim).unwrap_or_default()
}

fn bad(field: &str, reason: impl Into<String>) -> PluginError {
    PluginError::InvalidInput(FieldFailure { field: field.into(), reason: reason.into() })
}

thread_local! {
    /// Host commands this run has made so far. The guard below keeps a run inside a budget
    /// even if the design holds leftovers from elsewhere.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

/// The most host commands a run makes: the toolpath phase checks what it still needs against
/// this before it starts, and skips the toolpaths with a warning past it.
const CALL_BUDGET: usize = 250;

fn run(cmd: &str, params: &Value) -> Result<Value, PluginError> {
    if CALLS.get() >= CALL_BUDGET {
        return Err(PluginError::LimitExceeded(format!("this run has made {CALL_BUDGET} host commands: build fewer doors at a time")));
    }
    CALLS.set(CALLS.get() + 1);
    let reply = commands::run(cmd, &params.to_string())?;
    serde_json::from_str(&reply)
        .map_err(|e| PluginError::CommandFailed(CommandFailure { command: cmd.into(), reason: format!("reply is not JSON: {e}") }))
}

/// Remove the last run's doors: its features, newest first so a pattern goes before what
/// it patterns, then its parameters. Only `EH_`-prefixed names are touched: the toolpaths'
/// sketches go with them, and the toolpaths themselves with `remove_stale` before this.
fn cleanup() -> Result<(), PluginError> {
    let doc = run("document.inspect", &json!({ "timeline": "summary", "bodies": false }))?;
    if let Some(tl) = doc["timeline"].as_array() {
        for f in tl.iter().rev() {
            if f["name"].as_str().is_some_and(|n| n.starts_with("EH_")) {
                run("timeline.delete", &json!({ "feature": f["name"] }))?;
            }
        }
    }
    let list = run("parameters.list", &json!({}))?;
    if let Some(ps) = list["parameters"].as_array() {
        for pa in ps {
            if pa["name"].as_str().is_some_and(|n| n.starts_with("EH_")) {
                run("parameters.delete", &json!({ "name": pa["name"] }))?;
            }
        }
    }
    Ok(())
}

/// This plugin's toolpaths from an earlier run, removed by name before this run's are made:
/// a re-run makes them all again, and a create refuses a name the job already holds. A
/// routing toolpath is a job definition, not a drawing — removing one touches no sketch —
/// so this runs before `cleanup` takes the circles and outlines with it.
/// Returns the names removed.
fn remove_stale(list: &Value) -> Result<Vec<String>, PluginError> {
    let mut removed = Vec::new();
    let Some(toolpaths) = list["toolpaths"].as_array() else { return Ok(removed) };
    for tp in toolpaths {
        let Some(name) = tp["name"].as_str() else { continue };
        if routing::is_ours(tp) {
            run("routing.toolpath.delete", &json!({ "toolpath": name }))?;
            removed.push(name.to_string());
        }
    }
    Ok(removed)
}

/// The toolpath phase: change the job when the doors need it (`job`, a `routing.job_setup` call),
/// make the bits the run's toolpaths cut with as the design's tools (added when the design does not have them,
/// edited to the form's sizes when it does — the Routing tab's cutting data is left alone),
/// draw the circles and door outlines as the three sketches, and write the toolpaths over
/// them — pocket the cup holes, pocket or drill the screw holes by the form's choice, then
/// profile each door out — and compute them all in one wait. A SolidCraft command that fails
/// ends the whole run (and undoes it), so what could fail is checked first: without the
/// command budget, the toolpaths are skipped with a warning and the doors stand. Returns the
/// toolpath names made.
fn toolpath_phase(tools: &BitPlan, job: Option<&Value>, spec: &generator::Spec, warnings: &mut Vec<String>) -> Result<Vec<String>, PluginError> {
    let asks = routing::asks(spec);
    let (cups, screws) = generator::sketch_circles(spec);
    let outlines = generator::door_outlines(spec);
    // What the phase costs: the job setup, the tools, the three sketches (create + finish
    // each, and their circles and door outlines), the toolpaths, the regenerate, and the
    // closing read of their cutting data.
    let needed = cups.len() + screws.len() + outlines.len() + 6 + 1 + tools.calls.len() + asks.len() + 2;
    if CALLS.get() + needed > CALL_BUDGET {
        warnings.push(format!(
            "the toolpaths need {needed} more host commands than this run's budget has left: they were skipped (the doors and their pockets are complete); build fewer doors at a time"
        ));
        return Ok(vec![]);
    }
    // The job, when the doors need it changed, before the toolpaths read it.
    if let Some(job) = job {
        run("routing.job_setup", job)?;
    }
    // The bits: the form owns their sizes; what the user set beside them stays.
    for (cmd, params) in &tools.calls {
        run(cmd, params)?;
    }
    // The circles and door outlines, and each sketch's id for the toolpaths' sources. All
    // are made before the toolpaths: a source is its sketch's id.
    let mut ids: std::collections::HashMap<&str, u64> = std::collections::HashMap::new();
    for (sketch, circles) in [(routing::CUPS_SKETCH, &cups), (routing::SCREWS_SKETCH, &screws)] {
        run("sketch.create", &json!({ "plane": "XY", "name": sketch }))?;
        for c in circles {
            run("sketch.circle.center", &json!({ "center": [c.x, c.y], "radius": c.r }))?;
        }
        let done = run("sketch.finish", &json!({}))?;
        let id = done["sketch"].as_u64().ok_or_else(|| bad("sketch.finish", "its reply has no sketch id"))?;
        ids.insert(sketch, id);
    }
    run("sketch.create", &json!({ "plane": "XY", "name": routing::OUTLINES_SKETCH }))?;
    for [x0, y0, x1, y1] in &outlines {
        run("sketch.rectangle.two_point", &json!({ "p0": [x0, y0], "p1": [x1, y1] }))?;
    }
    let done = run("sketch.finish", &json!({}))?;
    let id = done["sketch"].as_u64().ok_or_else(|| bad("sketch.finish", "its reply has no sketch id"))?;
    ids.insert(routing::OUTLINES_SKETCH, id);
    // The toolpaths, in cutting order, each over the whole sketch its circles were picked
    // from — as the gadget's picks were.
    for ask in &asks {
        let mut params = ask.params.clone();
        params["sources"] = routing::all_profiles(ids[ask.sketch]);
        run(ask.command, &params)?;
    }
    // Compute them all in place, as the gadget's one-shot toolpaths were: a toolpath that
    // fails to compute is reported and left stale, not fatal — the doors and their pockets
    // stand.
    let regen = run("routing.toolpath.regenerate", &json!({ "wait": true }))?;
    if regen["running"].as_bool().unwrap_or(false) {
        warnings.push("a regeneration was already under way: the toolpaths are computed when it finishes".into());
    }
    for why in ["failed", "skipped"] {
        if let Some(entries) = regen[why].as_array() {
            for e in entries {
                let name = e["name"].as_str().unwrap_or("a toolpath");
                let why = e["why"].as_str().unwrap_or("no reason given");
                warnings.push(format!("the toolpath {name} was not computed ({why})"));
            }
        }
    }
    let ours = |n: &str| asks.iter().any(|a| a.name == n);
    warnings.extend(materials::cutting_warnings(&run("routing.list", &json!({}))?, ours));
    Ok(asks.iter().map(|a| a.name.to_string()).collect())
}

/// The one entry: read the form, check it, remove the last run's doors, build these.
fn build(p: &Value) -> Result<Value, PluginError> {
    let mut spec = generator::Spec::from_form(p)?;
    let mut warnings = spec.check()?;
    // The design's routing, read once: what an earlier run left is refused or removed by it, and
    // its tools are what the toolpath phase adds to or edits.
    let routed = run("routing.list", &json!({}))?;
    if !spec.toolpaths
        && let Some(why) = routing::left_behind(&routed)
    {
        return Err(bad("create_toolpaths", why));
    }
    // The design's job, which the doors run from the corner of.
    let held = if spec.toolpaths { run("routing.job_setup", &json!({}))? } else { Value::Null };
    spec.corner = routing::job_corner(&held);
    // What is said of cutting the doors out, and of the job they are cut in.
    let mut cut_said = Vec::new();
    if spec.toolpaths {
        cut_said = routing::job_warnings(&spec, &held);
        cut_said.extend(routing::gap_warning(spec.part_gap, spec.profile_bit, spec.door_count(), |v| routing::show(v, spec.inches)));
        warnings.extend(cut_said.iter().cloned());
    }
    let mut plan = generator::plan(&spec, warnings);
    let list = spec.toolpaths.then_some(&routed);
    // The job's material, and the form's when it picks another: only toolpaths are cut in it.
    let (job, changed) = if let Some(list) = list {
        let database = run("routing.material.list", &json!({}))?;
        let job = Material::of_job(list, &database);
        let changed = materials::picked(p, &job, &database);
        (job, changed)
    } else {
        (Material::default(), None)
    };
    let own = routing::own_bits(&spec);
    let used: Vec<String> = own.iter().map(|b| b.name.clone()).collect();
    let owned = if let Some(list) = list {
        let library = run("routing.library.list", &own_bits::starter_library())?;
        own_bits::plan_bits(&own, list, &library, changed.as_ref().unwrap_or(&job), machine_of(list))
    } else {
        BitPlan::default()
    };
    // The job as the doors need it, and the form's material when it isn't the job's.
    let mut job_call = if spec.toolpaths { routing::job_setup_call(&spec, &held) } else { None };
    if let Some(to) = &changed {
        job_call.get_or_insert_with(|| json!({}))["material_name"] = json!(to.name);
    }
    let removed = remove_stale(&routed)?;
    cleanup()?;
    for d in &plan.parameters {
        let mut params = json!({ "name": d.name, "expression": d.expression });
        if let Some(u) = &d.unit {
            params["unit"] = json!(u);
        }
        run("parameters.add", &params)?;
    }
    for (cmd, params) in &plan.commands {
        run(cmd, params)?;
    }
    let toolpaths = match list {
        Some(_) => toolpath_phase(&owned, job_call.as_ref(), &spec, &mut plan.warnings)?,
        None => vec![],
    };
    if toolpaths.is_empty() {
        // Skipped, short of commands: the job is as it was, and nothing is cut in it.
        plan.warnings.retain(|w| !cut_said.contains(w));
        if !removed.is_empty() {
            plan.warnings.push(format!("the last run's toolpaths were removed with the doors they cut: {}", removed.join(", ")));
        }
    }
    if !toolpaths.is_empty() {
        plan.warnings.extend(BitPlan::lines(&owned.warnings, &used));
    }
    // Said only when the job was changed: a run short of commands skips its toolpaths.
    let changed = changed.filter(|_| !toolpaths.is_empty());
    if let (Some(to), Some(list)) = (&changed, list) {
        plan.warnings.extend(materials::change_warning(&job, to, list, |n| {
            list["toolpaths"].as_array().into_iter().flatten().any(|t| t["name"] == n && routing::is_ours(t))
        }));
    }
    let material = changed.as_ref().unwrap_or(&job);
    Ok(json!({
        "speeds_and_feeds": if toolpaths.is_empty() { vec![] } else { BitPlan::lines(&owned.copied, &used) },
        "material": material.is_named().then_some(&material.name),
        "doors": plan.doors,
        "hinges": plan.hinges,
        "placement": spec.placement.name(),
        "screw_holes": spec.screw_mode.name(),
        "toolpaths": toolpaths,
        "warnings": plan.warnings,
    }))
}

impl exports::craft::plugin::entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let p: Value =
            if params.trim().is_empty() { json!({}) } else { serde_json::from_str(&params).map_err(|e| bad("params", format!("not JSON: {e}")))? };
        if !p.is_object() {
            return Err(bad("params", "must be a JSON object"));
        }
        match entry.as_str() {
            "euro-hinge" => build(&p).map(|v| v.to_string()),
            other => Err(PluginError::Unsupported(format!("unknown entry {other}"))),
        }
    }
}

impl exports::craft::plugin::dialog_provider::Guest for Plugin {
    /// The Material field: the database's materials, starting on the job's, and which of the run's
    /// bits have no cutting data for the one picked. It only reads the design.
    fn update_fields(entry: String, values: String) -> Result<String, PluginError> {
        if entry != "euro-hinge" {
            return Ok("{}".into());
        }
        let values: Value = serde_json::from_str(&values).unwrap_or_else(|_| json!({}));
        let mut out = serde_json::Map::new();
        let read = |cmd: &str| run(cmd, &json!({})).unwrap_or_default();
        if let Ok(list) = run("routing.list", &json!({})) {
            let database = read("routing.material.list");
            let job = Material::of_job(&list, &database);
            let material = materials::picked(&values, &job, &database).unwrap_or_else(|| job.clone());
            let machine = machine_of(&list);
            // The bits a run of the form as it stands would cut with; none while a field can't be read.
            let own = generator::Spec::from_form(&values).map(|s| routing::own_bits(&s)).unwrap_or_default();
            let library = run("routing.library.list", &own_bits::starter_library()).unwrap_or_default();
            let used: Vec<String> = own.iter().map(|b| b.name.clone()).collect();
            let lacking = own_bits::plan_bits(&own, &list, &library, &material, machine).lacking_of(used, &own, &list, &material, machine);
            out.insert("material".into(), materials::field(&job, &material, &lacking, &database));
        }
        Ok(Value::Object(out).to_string())
    }
}

export!(Plugin);
