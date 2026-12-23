//! The routing toolpaths the run asks for: "Hinge Hole Pocket" over the cup circles, the
//! screw holes milled as pockets or drilled, by the run's Screw holes choice, and "Hinge
//! Door Profile" cutting each door out — as the gadget's milling options make them. They are the
//! design's own routing toolpaths, made by the native `routing.*` commands over the sketches
//! the run draws: drawn, timed, and editable or redrawable from the Routing tab like one made
//! from its own form. Nothing here calls SolidCraft, so it is unit-tested natively.

use crate::generator::Spec;
use crate::own_bits::OwnBit;
use serde_json::{Value, json};

pub const CUPS_SKETCH: &str = "EH_HingeCups";
pub const SCREWS_SKETCH: &str = "EH_ScrewHoles";
pub const OUTLINES_SKETCH: &str = "EH_DoorOutlines";
pub const CUP_PATH: &str = "Hinge Hole Pocket";
pub const SCREWS_MILLED: &str = "Milled Screw Holes";
pub const SCREWS_DRILLED: &str = "Drilled Screw Holes";
pub const DOOR_PROFILE: &str = "Hinge Door Profile";
/// What [`DOOR_PROFILE`] was called before it had a name of its own: the Cabinet Door plugin's had
/// it too.
const OLD_DOOR_PROFILE: &str = "Door Profile";

/// The names this plugin's toolpaths can carry: a re-run removes all of them and makes its
/// own again, so a create never meets a name the job already holds.
pub const OURS: [&str; 4] = [CUP_PATH, SCREWS_MILLED, SCREWS_DRILLED, DOOR_PROFILE];

/// Whether a toolpath of `routing.list`'s is this plugin's, from an earlier run. An old one named
/// "Door Profile" is when it cuts with this plugin's own bit.
pub fn is_ours(toolpath: &Value) -> bool {
    match toolpath["name"].as_str() {
        Some(OLD_DOOR_PROFILE) => toolpath["kind"]["tool"]["library_name"] == PROFILE_TOOL,
        Some(name) => OURS.contains(&name),
        None => false,
    }
}

/// Why a run with the toolpaths off can't go ahead: the design still holds toolpaths of an earlier
/// run, which cut the doors this one would replace. `None` when it holds none.
pub fn left_behind(list: &Value) -> Option<String> {
    let names: Vec<&str> = list["toolpaths"].as_array()?.iter().filter(|t| is_ours(t)).filter_map(|t| t["name"].as_str()).collect();
    (!names.is_empty()).then(|| {
        format!(
            "the design still has the last run's toolpaths ({}), which cut the doors this run would replace: turn Create toolpaths on to make them again, or delete them first. Nothing was changed",
            names.join(", ")
        )
    })
}

/// The design tools the run's toolpaths cut with: the form's bit diameters, under names the
/// run owns. The form owns the sizes; the Routing tab owns the cutting data beside them.
pub const CUP_TOOL: &str = "EH_CupBit";
pub const SCREW_TOOL: &str = "EH_ScrewBit";
pub const DRILL_TOOL: &str = "EH_DrillBit";
pub const PROFILE_TOOL: &str = "EH_ProfileBit";

/// One toolpath the run asks for: the command that makes it, its name and the sketch it
/// cuts, and its parameters less `sources` — the tool, the depth and the form's choices, for
/// the caller to give its sources once the sketches are drawn.
pub struct Ask {
    pub command: &'static str,
    pub name: &'static str,
    pub sketch: &'static str,
    pub params: Value,
}

/// A pocket to the gadget's settings: offset clearing, no allowance, no finishing lap,
/// plunged (the gadget ramps none). Feeds, speeds, pass depth and stepover are the tool's:
/// they live on the design tool, and the Routing tab edits them there.
fn pocket_ask(name: &'static str, sketch: &'static str, tool: &'static str, depth: f64) -> Ask {
    Ask {
        command: "routing.toolpath.pocket",
        name,
        sketch,
        params: json!({
            "name": name,
            "tool": tool,
            "depth": depth,
            "style": "offset",
            "allowance": 0.0,
            "final_pass": 0.0,
            "ramp_angle_deg": 0.0,
        }),
    }
}

/// The run's toolpaths, in cutting order: the pockets, then the doors cut out. (The gadget
/// lists its door profile first; cutting the doors free before pocketing them would leave the
/// pockets to be cut in loose parts.)
pub fn asks(spec: &Spec) -> Vec<Ask> {
    let mut out = vec![pocket_ask(CUP_PATH, CUPS_SKETCH, CUP_TOOL, spec.cup_depth)];
    match spec.screw_mode {
        // Milled to the form's Screw hole depth (the gadget mills them to the cup's).
        crate::generator::ScrewMode::Pocketing => {
            out.push(pocket_ask(SCREWS_MILLED, SCREWS_SKETCH, SCREW_TOOL, spec.screw_hole_depth));
        }
        // Drilled to their own depth, pecking and lifting clear between pecks, as the gadget's
        // peck drilling does (the routing peck is a depth, not the gadget's retract gap).
        crate::generator::ScrewMode::Drilling => out.push(Ask {
            command: "routing.toolpath.drill",
            name: SCREWS_DRILLED,
            sketch: SCREWS_SKETCH,
            params: json!({
                "name": SCREWS_DRILLED,
                "tool": DRILL_TOOL,
                "depth": spec.screw_hole_depth,
                "peck": 2.0,
                "full_retract": true,
            }),
        }),
    }
    // Each door cut out: outside its outline, through its thickness, climb, plunged, with the
    // form's tabs (none by default, as the gadget's profile has).
    out.push(Ask {
        command: "routing.toolpath.profile",
        name: DOOR_PROFILE,
        sketch: OUTLINES_SKETCH,
        params: json!({
            "name": DOOR_PROFILE,
            "tool": PROFILE_TOOL,
            "depth": spec.door_t,
            "side": "outside",
            "direction": "climb",
            "allowance": 0.0,
            "final_pass": 0.0,
            "ramp_angle_deg": 0.0,
            "tabs": spec.profile_tabs,
        }),
    });
    out
}

/// The tools the run's toolpaths cut with: (name, kind, diameter), in cutting order.
pub fn tools(spec: &Spec) -> Vec<(&'static str, &'static str, f64)> {
    let mut out = vec![(CUP_TOOL, "end_mill", spec.cup_bit)];
    match spec.screw_mode {
        crate::generator::ScrewMode::Pocketing => out.push((SCREW_TOOL, "end_mill", spec.screw_bit)),
        crate::generator::ScrewMode::Drilling => out.push((DRILL_TOOL, "drill", spec.drill_bit)),
    }
    out.push((PROFILE_TOOL, "end_mill", spec.profile_bit));
    out
}

/// [`tools`] as the shared bit plan takes them.
pub fn own_bits(spec: &Spec) -> Vec<OwnBit> {
    tools(spec).into_iter().map(|(name, kind, diameter)| OwnBit { name: name.into(), kind: kind.into(), diameter, angle_deg: None }).collect()
}

/// What the doors need of the material, mm: their bounding box — they run along X from its corner,
/// one part gap apart, as the generator lays them out — and one door's thickness.
fn needs(s: &Spec) -> (f64, f64, f64) {
    let n = s.door_count() as f64;
    (n * s.door_w() + (n - 1.0) * s.part_gap, s.door_h(), s.door_t)
}

/// A length as the reply gives it, in the form's units.
pub fn show(mm: f64, inches: bool) -> String {
    if inches { format!("{} in", (mm / 25.4 * 10_000.0).round() / 10_000.0) } else { format!("{} mm", (mm * 1000.0).round() / 1000.0) }
}

/// The Job Setup write, or None when the design's job needs none. A design with no job gets one at
/// the origin with the size and thickness the doors need. A design that has one keeps its corner,
/// its thickness and its size: every other toolpath in it is placed by them. Its material only
/// grows, when the doors don't fit on it. [`job_warnings`] says what differed. The job's type and
/// units are never given. `held` is a `routing.job_setup` read's reply.
pub fn job_setup_call(s: &Spec, held: &Value) -> Option<Value> {
    let (w, h, thickness) = needs(s);
    let Some(job) = held.get("job").filter(|j| !j.is_null()) else {
        return Some(json!({ "width": w, "height": h, "thickness": thickness, "x": 0.0, "y": 0.0 }));
    };
    let (hw, hh) = (job["width"].as_f64().unwrap_or(0.0), job["height"].as_f64().unwrap_or(0.0));
    (w > hw + 1e-9 || h > hh + 1e-9).then(|| json!({ "width": w.max(hw), "height": h.max(hh) }))
}

/// The corner of the design's job, where the doors are laid out from; the origin when it has none.
pub fn job_corner(held: &Value) -> (f64, f64) {
    let job = &held["job"];
    (job["x"].as_f64().unwrap_or(0.0), job["y"].as_f64().unwrap_or(0.0))
}

/// What the run says when the design's job is not what the doors would have set.
pub fn job_warnings(s: &Spec, held: &Value) -> Vec<String> {
    let Some(job) = held.get("job").filter(|j| !j.is_null()) else { return Vec::new() };
    let (w, h, thickness) = needs(s);
    let u = |v: f64| show(v, s.inches);
    let mut out = Vec::new();
    let (x, y) = job_corner(held);
    if x != 0.0 || y != 0.0 {
        out.push(format!("the design's job has its corner at {}, {}: the run keeps it and lays the doors out from there", u(x), u(y)));
    }
    let stock = job["thickness"].as_f64().unwrap_or(thickness);
    if (stock - thickness).abs() > 1e-6 {
        let so = if stock > thickness {
            format!("cutting them out stops {} above the bottom of it, and they stay joined to it", u(stock - thickness))
        } else {
            format!("cutting them out goes {} below the bottom of it", u(thickness - stock))
        };
        out.push(format!(
            "the design's job has {} thick material and the doors are {} thick: the run changes neither, so {so}. Make the two the same",
            u(stock),
            u(thickness)
        ));
    }
    let (hw, hh) = (job["width"].as_f64().unwrap_or(0.0), job["height"].as_f64().unwrap_or(0.0));
    if w > hw + 1e-9 || h > hh + 1e-9 {
        out.push(format!("the job's material grows to hold the doors: {} x {} becomes {} x {}", u(hw), u(hh), u(w.max(hw)), u(h.max(hh))));
    }
    out
}

/// What the run says when the bit that cuts the doors out is wider than the gap between them: it
/// cuts into the next door. The gap is the form's, so it is said, never changed.
pub fn gap_warning(gap: f64, bit: f64, doors: usize, show: impl Fn(f64) -> String) -> Option<String> {
    (doors > 1 && gap < bit - 1e-9).then(|| {
        format!(
            "the gap between the doors ({}) is narrower than the {} bit that cuts them out: it cuts into the next door. Make the gap at least {}",
            show(gap),
            show(bit),
            show(bit)
        )
    })
}

/// Every circle of a sketch, as a toolpath's source: the picks are the whole sketch, as the
/// gadget's picks were.
pub fn all_profiles(sketch_id: u64) -> Value {
    json!([{ "type": "profiles", "sketch": sketch_id, "loops": [] }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{Placement, ScrewMode};
    use serde_json::json;

    fn spec(mode: ScrewMode) -> Spec {
        let mut s = Spec::from_form(&json!({})).unwrap();
        s.screw_mode = mode;
        s
    }

    #[test]
    fn pocketing_asks_for_two_pockets() {
        let mut s = spec(ScrewMode::Pocketing);
        s.screw_hole_depth = 10.0;
        let a = asks(&s);
        assert_eq!(a.len(), 3);
        let (cup, screws) = (&a[0], &a[1]);
        assert_eq!((cup.command, cup.sketch, cup.name), ("routing.toolpath.pocket", CUPS_SKETCH, CUP_PATH));
        assert_eq!(cup.params["tool"], CUP_TOOL);
        assert!((cup.params["depth"].as_f64().unwrap() - 13.0).abs() < 1e-9);
        assert_eq!(cup.params["style"], "offset");
        assert!(cup.params.get("sources").is_none(), "the sources are added once the sketch exists");
        assert_eq!((screws.command, screws.sketch, screws.name), ("routing.toolpath.pocket", SCREWS_SKETCH, SCREWS_MILLED));
        assert!((screws.params["depth"].as_f64().unwrap() - 10.0).abs() < 1e-9, "milled to the screw depth, not the cup's");
        assert_eq!(screws.params["tool"], SCREW_TOOL);
    }

    #[test]
    fn drilling_drills_to_the_screw_depth() {
        let mut s = spec(ScrewMode::Drilling);
        s.screw_hole_depth = 15.0;
        let a = asks(&s);
        let screws = &a[1];
        assert_eq!((screws.command, screws.name), ("routing.toolpath.drill", SCREWS_DRILLED));
        assert!((screws.params["depth"].as_f64().unwrap() - 15.0).abs() < 1e-9);
        assert_eq!(screws.params["tool"], DRILL_TOOL);
        assert_eq!(screws.params["peck"], 2.0);
        assert_eq!(screws.params["full_retract"], true);
        assert_eq!(a[0].name, CUP_PATH, "the cup pocket is the same in either mode");
    }

    #[test]
    fn the_doors_are_cut_out_last() {
        let mut s = spec(ScrewMode::Drilling);
        s.profile_tabs = 4;
        let a = asks(&s);
        let p = a.last().unwrap();
        assert_eq!((p.command, p.sketch, p.name), ("routing.toolpath.profile", OUTLINES_SKETCH, DOOR_PROFILE));
        assert!((p.params["depth"].as_f64().unwrap() - 19.0).abs() < 1e-9, "through the door");
        assert_eq!(p.params["side"], "outside");
        assert_eq!(p.params["direction"], "climb");
        assert_eq!(p.params["tabs"], 4);
        assert_eq!(p.params["tool"], PROFILE_TOOL);
        assert_eq!(spec(ScrewMode::Pocketing).profile_tabs, 0, "no tabs by default, as the gadget");
    }

    #[test]
    fn placements_reach_every_door() {
        for pl in Placement::ALL {
            let s = Spec::from_form(&json!({"placement": pl})).unwrap();
            let (cups, screws) = crate::generator::sketch_circles(&s);
            assert_eq!(cups.len(), s.door_count() * s.count);
            assert_eq!(screws.len(), 2 * cups.len());
        }
    }

    #[test]
    fn the_tools_are_the_forms_bits() {
        let s = spec(ScrewMode::Pocketing);
        let t = tools(&s);
        assert_eq!(t.len(), 3);
        assert_eq!((t[0].0, t[0].1, t[0].2), (CUP_TOOL, "end_mill", 6.35));
        assert_eq!((t[1].0, t[1].1), (SCREW_TOOL, "end_mill"));
        assert_eq!((t[2].0, t[2].1), (PROFILE_TOOL, "end_mill"));
        let d = tools(&spec(ScrewMode::Drilling));
        assert_eq!((d[1].0, d[1].1, d[1].2), (DRILL_TOOL, "drill", 1.5875), "the drill is a drill");
    }

    #[test]
    fn the_material_covers_every_door() {
        let mut s = Spec::from_form(&json!({"door_sets": 2, "doors_per": 2})).unwrap();
        s.part_gap = 10.0;
        // Four doors: two openings' worth of width plus three part gaps.
        assert_eq!(needs(&s), (4.0 * s.door_w() + 3.0 * 10.0, s.door_h(), s.door_t));
    }

    #[test]
    fn a_held_job_keeps_its_corner_thickness_and_size() {
        let s = Spec::from_form(&json!({"door_sets": 2, "doors_per": 2})).unwrap();
        let (w, h, t) = needs(&s);
        // No job: the run's own, at the origin.
        for held in [json!({}), json!({ "job": null })] {
            let j = job_setup_call(&s, &held).unwrap();
            assert_eq!(j, json!({ "width": w, "height": h, "thickness": t, "x": 0.0, "y": 0.0 }));
            assert!(job_warnings(&s, &held).is_empty());
        }
        // A bigger job, elsewhere and thicker: nothing is written, and both differences are said.
        let held = json!({ "job": { "width": w + 500.0, "height": h + 500.0, "thickness": t + 6.0, "x": 50.0, "y": 30.0 } });
        assert_eq!(job_setup_call(&s, &held), None);
        assert_eq!(job_corner(&held), (50.0, 30.0));
        let said = job_warnings(&s, &held);
        assert!(said.len() == 2 && said[0].contains("corner") && said[1].contains("stay joined"), "{said:?}");
        // One too short: its height grows, and nothing else changes.
        let held = json!({ "job": { "width": w + 500.0, "height": h - 100.0, "thickness": t, "x": 0.0, "y": 0.0 } });
        assert_eq!(job_setup_call(&s, &held), Some(json!({ "width": w + 500.0, "height": h })));
        let said = job_warnings(&s, &held);
        assert!(said.len() == 1 && said[0].contains("grows"), "{said:?}");
    }

    #[test]
    fn a_gap_narrower_than_the_bit_is_said() {
        assert_eq!((show(6.35, false), show(6.35, true)), ("6.35 mm".into(), "0.25 in".into()), "in the form's units");
        let show = |v: f64| format!("{v} mm");
        let said = gap_warning(6.0, 6.35, 2, show).unwrap();
        assert!(said.contains("6 mm") && said.contains("at least 6.35 mm"), "{said}");
        assert_eq!(gap_warning(6.35, 6.35, 2, show), None, "a gap as wide as the bit is enough");
        assert_eq!(gap_warning(6.0, 6.35, 1, show), None, "one door has no next one");
    }

    #[test]
    fn an_old_door_profile_is_told_from_the_cabinet_plugins() {
        let named = |name: &str, tool: &str| json!({ "name": name, "kind": { "type": "profile", "tool": { "library_name": tool } } });
        assert!(is_ours(&named("Door Profile", PROFILE_TOOL)));
        assert!(!is_ours(&named("Door Profile", "MD_ProfileBit")) && !is_ours(&named("Door Profile", "1/4 in end mill")));
        assert!(is_ours(&named(DOOR_PROFILE, PROFILE_TOOL)) && !is_ours(&named("Cabinet Door Profile", "MD_ProfileBit")));
    }

    #[test]
    fn only_this_plugins_own_toolpaths_stop_a_run_without_toolpaths() {
        let named = |name: &str| json!({ "name": name, "kind": { "tool": { "library_name": "MD_ProfileBit" } } });
        let list = json!({ "toolpaths": [named(CUP_PATH), named("Door Profile"), named("Nameplate"), named(DOOR_PROFILE)] });
        let why = left_behind(&list).unwrap();
        assert!(why.contains("(Hinge Hole Pocket, Hinge Door Profile)"), "{why}");
        assert_eq!(left_behind(&json!({ "toolpaths": [named("Door Profile"), named("Nameplate")] })), None);
        assert_eq!(left_behind(&json!({ "toolpaths": [] })), None);
        assert_eq!(left_behind(&json!({})), None, "a design with no job");
    }

    #[test]
    fn every_source_picks_whole_sketches() {
        let src = all_profiles(7);
        assert_eq!(src, json!([{"type": "profiles", "sketch": 7, "loops": []}]));
    }
}
