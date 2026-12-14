//! The routing toolpaths the run asks for: "Hinge Hole Pocket" over the cup circles, the
//! screw holes milled as pockets or drilled, by the run's Screw holes choice, and "Door
//! Profile" cutting each door out — as the gadget's milling options make them. They are the
//! design's own routing toolpaths, made by the native `routing.*` commands over the sketches
//! the run draws: drawn, timed, and editable or redrawable from the Routing tab like one made
//! from its own form. Nothing here calls SolidCraft, so it is unit-tested natively.

use serde_json::{Value, json};

pub const CUPS_SKETCH: &str = "EH_HingeCups";
pub const SCREWS_SKETCH: &str = "EH_ScrewHoles";
pub const OUTLINES_SKETCH: &str = "EH_DoorOutlines";
pub const CUP_PATH: &str = "Hinge Hole Pocket";
pub const SCREWS_MILLED: &str = "Milled Screw Holes";
pub const SCREWS_DRILLED: &str = "Drilled Screw Holes";
pub const DOOR_PROFILE: &str = "Door Profile";

/// The names this plugin's toolpaths can carry: a re-run removes all of them and makes its
/// own again, so a create never meets a name the job already holds.
pub const OURS: [&str; 4] = [CUP_PATH, SCREWS_MILLED, SCREWS_DRILLED, DOOR_PROFILE];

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
/// lists Door Profile first; cutting the doors free before pocketing them would leave the
/// pockets to be cut in loose parts.)
pub fn asks(spec: &crate::generator::Spec) -> Vec<Ask> {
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
pub fn tools(spec: &crate::generator::Spec) -> Vec<(&'static str, &'static str, f64)> {
    let mut out = vec![(CUP_TOOL, "end_mill", spec.cup_bit)];
    match spec.screw_mode {
        crate::generator::ScrewMode::Pocketing => out.push((SCREW_TOOL, "end_mill", spec.screw_bit)),
        crate::generator::ScrewMode::Drilling => out.push((DRILL_TOOL, "drill", spec.drill_bit)),
    }
    out.push((PROFILE_TOOL, "end_mill", spec.profile_bit));
    out
}

/// The tool `list` (a `routing.list` reply) holds under `name`, if the design has one.
fn held<'a>(list: &'a Value, name: &str) -> Option<&'a Value> {
    list["tools"].as_array()?.iter().find(|t| t["name"].as_str() == Some(name))
}

/// The tools the run cuts with that the design does not have yet: added as they stand.
pub fn missing_tools(list: &Value, spec: &crate::generator::Spec) -> Vec<(&'static str, &'static str, f64)> {
    tools(spec).into_iter().filter(|(name, _, _)| held(list, name).is_none()).collect()
}

/// The tools the design has but the form's sizes disagree with: edited to them, kind and
/// diameter — these four are the run's bits — while the cutting data beside them is left as
/// the Routing tab set it.
pub fn tool_edits(list: &Value, spec: &crate::generator::Spec) -> Vec<Value> {
    tools(spec)
        .into_iter()
        .filter_map(|(name, kind, diameter)| {
            let t = held(list, name)?;
            let off = t["diameter"].as_f64() != Some(diameter) || t["kind"].as_str() != Some(kind);
            off.then(|| json!({ "tool": name, "kind": kind, "diameter": diameter }))
        })
        .collect()
}

/// The material the job's toolpaths are cut in, as a `routing.job_setup` call: the doors'
/// bounding box — they run along X from the origin, one part gap apart, as the generator lays
/// them out — and one door's thickness. The job's type and units are not given: the design
/// keeps what it holds (single-sided millimetres until it says otherwise).
pub fn job_setup(spec: &crate::generator::Spec) -> Value {
    let n = spec.door_count() as f64;
    json!({
        "width": n * spec.door_w() + (n - 1.0) * spec.part_gap,
        "height": spec.door_h(),
        "thickness": spec.door_t,
        "x": 0.0,
        "y": 0.0,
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
    use crate::generator::{Placement, ScrewMode, Spec};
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
    fn the_designs_tools_are_added_or_edited_to_the_forms() {
        let s = spec(ScrewMode::Pocketing);
        // Nothing in the design: every tool is added.
        let empty = json!({"tools": []});
        assert_eq!(missing_tools(&empty, &s).len(), 3);
        assert!(tool_edits(&empty, &s).is_empty());
        // The design holds the cup bit at the form's size and the profile bit at the user's.
        let held = json!({"tools": [
            {"name": CUP_TOOL, "kind": "end_mill", "diameter": 6.35},
            {"name": PROFILE_TOOL, "kind": "end_mill", "diameter": 9.525}
        ]});
        let missing = missing_tools(&held, &s);
        assert_eq!(missing.len(), 1, "only the screw bit is missing");
        assert_eq!(missing[0].0, SCREW_TOOL);
        let edits = tool_edits(&held, &s);
        assert_eq!(edits.len(), 1, "only the profile bit is off");
        assert_eq!(edits[0]["tool"], PROFILE_TOOL);
        assert!((edits[0]["diameter"].as_f64().unwrap() - 6.35).abs() < 1e-9);
    }

    #[test]
    fn the_material_covers_every_door() {
        let mut s = Spec::from_form(&json!({"door_sets": 2, "doors_per": 2})).unwrap();
        s.part_gap = 10.0;
        let j = job_setup(&s);
        // Four doors: two openings' worth of width plus three part gaps.
        let want = 4.0 * s.door_w() + 3.0 * 10.0;
        assert!((j["width"].as_f64().unwrap() - want).abs() < 1e-9, "{j}");
        assert!((j["height"].as_f64().unwrap() - s.door_h()).abs() < 1e-9);
        assert!((j["thickness"].as_f64().unwrap() - s.door_t).abs() < 1e-9);
        assert_eq!(j["x"], json!(0.0), "the doors start at the origin");
        assert_eq!(j["y"], json!(0.0));
        assert!(j.get("job_type").is_none() && j.get("units").is_none(), "the job's type and units are the design's");
    }

    #[test]
    fn every_source_picks_whole_sketches() {
        let src = all_profiles(7);
        assert_eq!(src, json!([{"type": "profiles", "sketch": 7, "loops": []}]));
    }
}
