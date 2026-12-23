//! The generator: the form's values as a resolved spec, then the SolidCraft command
//! sequence that builds the doors — parametric panels with the hinge-cup pockets and
//! screw holes already cut. Every parameter and feature it makes is prefixed `EH_`, so a
//! re-run can remove the last run's first.
//!
//! The geometry is EasyEuroHingeMaker v4.6's, exactly:
//! - door = opening + overlaps (`DrawDoor`); `DoorsPer = 2` splits the opening in two
//!   leaves of `FrameW*0.5 - (OvSide + Kerf/2) + 2*OvSide`, hinged Left then Right;
//! - hinges evenly spaced between two `CornerDistance` insets, `(edge - 2*inset)/(count - 1)`;
//! - the cup centre `CupSetBack + CupDia/2 + Overlap` inboard of the hinge edge — the
//!   gadget's `DrawHingeHole` adds the door's overlap on that edge (OvSide for left/right
//!   hinges, OvTop for top, OvBot for bottom);
//! - the two screw holes `ScrewSetBack` further inboard of the cup centre, `ScrewCenter`
//!   apart across the hinge line;
//! - the screw holes as deep as the form's Screw hole depth, milled ("Pocketing") or drilled
//!   ("Drilling"). (The gadget mills them to the cup's depth whatever that field says; this
//!   port honours the field in both modes.)
//! - each door's top face on the design's XY plane (Z 0 down to −thickness): the routing
//!   job's material top, so its toolpaths sit in the door's pockets.
//!
//! Pure — no SolidCraft calls — so it is unit-tested natively, with a small expression
//! evaluator that checks the emitted expressions against analytic volumes.

use crate::{bad, craft::plugin::types::PluginError, form};
use serde_json::{Value, json};

/// Which edge of the door the hinges run up (the gadget's Placement).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    Left,
    Right,
    Top,
    Bottom,
}

impl Placement {
    pub const ALL: [&'static str; 4] = ["Left", "Right", "Top", "Bottom"];
    pub fn name(self) -> &'static str {
        match self {
            Placement::Left => "Left",
            Placement::Right => "Right",
            Placement::Top => "Top",
            Placement::Bottom => "Bottom",
        }
    }
}

/// How the screw holes are made (the gadget's DrillOrMillScrews).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrewMode {
    /// Milled as pockets.
    Pocketing,
    /// Drilled to their own depth.
    Drilling,
}

impl ScrewMode {
    pub const ALL: [&'static str; 2] = ["Pocketing", "Drilling"];
    pub fn name(self) -> &'static str {
        match self {
            ScrewMode::Pocketing => "Pocketing",
            ScrewMode::Drilling => "Drilling",
        }
    }
}

/// The most doors one run may build: the run's host-call budget (256) covers about 10
/// calls a door after cleanup.
pub const MAX_DOORS: usize = 20;

/// The form's values, resolved to mm and checked against the gadget's validators.
#[derive(Debug, Clone, PartialEq)]
pub struct Spec {
    pub frame_w: f64,
    pub frame_h: f64,
    pub ov_side: f64,
    pub ov_top: f64,
    pub ov_bot: f64,
    pub door_t: f64,
    pub count: usize,
    pub corner_inset: f64,
    pub part_gap: f64,
    /// Whether the form is in inches: the reply gives its lengths in the same units.
    pub inches: bool,
    /// The job's corner, which the doors run from, mm. The design's, not the form's.
    pub corner: (f64, f64),
    pub door_sets: usize,
    pub doors_per: usize,
    pub kerf: f64,
    pub cup_dia: f64,
    pub cup_depth: f64,
    pub cup_set_back: f64,
    pub screw_center: f64,
    pub screw_dia: f64,
    pub screw_hole_depth: f64,
    pub screw_set_back: f64,
    pub edge_min: f64,
    pub placement: Placement,
    pub screw_mode: ScrewMode,
    /// Write routing toolpaths over the circles, as the gadget's milling options do.
    pub toolpaths: bool,
    /// The bits the toolpaths' tools are sized to (the gadget's dialog fields: the form owns
    /// the sizes; the Routing tab owns the cutting data beside them).
    pub cup_bit: f64,
    pub screw_bit: f64,
    pub drill_bit: f64,
    /// The Hinge Door Profile toolpath's bit, and its holding tabs per door (0: none, as the gadget).
    pub profile_bit: f64,
    pub profile_tabs: usize,
}

impl Spec {
    /// The form's values, in mm. Missing fields take the defaults the design was verified
    /// with (the gadget's registry defaults, converted, and a sensible metric opening).
    pub fn from_form(p: &Value) -> Result<Spec, PluginError> {
        let units = form::one_of(p, "units", "mm", &["mm", "in"])?;
        let k = if units == "in" { 25.4 } else { 1.0 };
        let len = |key: &str, d: f64| form::length_mm(p, key, d, k);
        let count = |key: &str, d: f64| form::num(p, key, d);
        let spec = Spec {
            frame_w: len("frame_w", 450.0)?,
            frame_h: len("frame_h", 700.0)?,
            ov_side: len("ov_side", 16.0)?,
            ov_top: len("ov_top", 16.0)?,
            ov_bot: len("ov_bot", 16.0)?,
            door_t: len("door_t", 19.0)?,
            count: count("count", 2.0)? as usize,
            corner_inset: len("corner_inset", 88.9)?,
            part_gap: len("part_gap", 38.1)?,
            inches: units == "in",
            corner: (0.0, 0.0),
            door_sets: count("door_sets", 1.0)? as usize,
            doors_per: count("doors_per", 1.0)? as usize,
            kerf: len("door_kerf", 3.175)?,
            cup_dia: len("cup_dia", 35.0)?,
            cup_depth: len("cup_depth", 13.0)?,
            cup_set_back: len("cup_set_back", 6.35)?,
            screw_center: len("screw_center", 45.0)?,
            screw_dia: len("screw_dia", 8.0)?,
            screw_hole_depth: len("screw_depth", 13.0)?,
            screw_set_back: len("screw_set_back", 17.5)?,
            edge_min: len("edge_min", 11.0)?,
            placement: match form::one_of(p, "placement", "Left", &Placement::ALL)?.as_str() {
                "Right" => Placement::Right,
                "Top" => Placement::Top,
                "Bottom" => Placement::Bottom,
                _ => Placement::Left,
            },
            screw_mode: match form::one_of(p, "screw_mode", "Pocketing", &ScrewMode::ALL)?.as_str() {
                "Drilling" => ScrewMode::Drilling,
                _ => ScrewMode::Pocketing,
            },
            toolpaths: form::flag(p, "create_toolpaths", true)?,
            cup_bit: len("cup_bit_dia", 6.35)?,
            screw_bit: len("screw_bit_dia", 3.175)?,
            drill_bit: len("drill_bit_dia", 1.5875)?,
            profile_bit: len("profile_bit_dia", 6.35)?,
            profile_tabs: count("profile_tabs", 0.0)? as usize,
        };
        let tabs = form::num(p, "profile_tabs", 0.0)?;
        if !(tabs >= 0.0 && tabs.fract() == 0.0 && tabs <= 100.0) {
            return Err(bad("profile_tabs", format!("can't read {tabs}: it must be a whole number from 0 to 100")));
        }
        // Counts must be whole numbers.
        for (v, key) in
            [(form::num(p, "count", 2.0)?, "count"), (form::num(p, "door_sets", 1.0)?, "door_sets"), (form::num(p, "doors_per", 1.0)?, "doors_per")]
        {
            if !(v >= 1.0 && v.fract() == 0.0 && v <= 1e6) {
                return Err(bad(key, format!("can't read {v}: it must be a whole number of 1 or more")));
            }
        }
        Ok(spec)
    }

    /// The gadget's validators (CheckHingeValues, CheckHardwareValues) as errors; the port
    /// README's sanity limits as warnings.
    pub fn check(&self) -> Result<Vec<String>, PluginError> {
        let pos = |field: &str, key: &str, v: f64| -> Result<(), PluginError> {
            // NaN is refused too.
            if v.is_nan() || v <= 0.0 {
                return Err(bad(key, format!("{field} must be greater than zero")));
            }
            Ok(())
        };
        pos("The opening width", "frame_w", self.frame_w)?;
        pos("The opening height", "frame_h", self.frame_h)?;
        pos("The door thickness", "door_t", self.door_t)?;
        pos("The hinge spec's edge minimum", "edge_min", self.edge_min)?;
        pos("Hinge cup set back (A)", "cup_set_back", self.cup_set_back)?;
        pos("Hinge cup depth", "cup_depth", self.cup_depth)?;
        pos("Hinge cup diameter", "cup_dia", self.cup_dia)?;
        pos("Screw centres", "screw_center", self.screw_center)?;
        pos("Screw hole set back", "screw_set_back", self.screw_set_back)?;
        pos("Screw hole diameter", "screw_dia", self.screw_dia)?;
        pos("Screw hole depth", "screw_depth", self.screw_hole_depth)?;
        if self.toolpaths {
            pos("Cup pocket bit diameter", "cup_bit_dia", self.cup_bit)?;
            pos("Screw pocketing bit diameter", "screw_bit_dia", self.screw_bit)?;
            pos("Screw drill diameter", "drill_bit_dia", self.drill_bit)?;
            pos("Profile bit diameter", "profile_bit_dia", self.profile_bit)?;
        }
        if self.kerf < 0.0 {
            return Err(bad("door_kerf", "the door kerf cannot be negative"));
        }
        if self.frame_w < 5.0 * self.edge_min {
            return Err(bad(
                "frame_w",
                format!(
                    "the opening is too small for a {} mm edge minimum: it must be at least {} mm wide",
                    form_num(self.edge_min),
                    form_num(5.0 * self.edge_min)
                ),
            ));
        }
        if self.corner_inset < self.edge_min {
            return Err(bad(
                "corner_inset",
                format!("the corner distance is smaller than the hinge spec's edge minimum ({})", form_num(self.edge_min)),
            ));
        }
        if self.count < 2 {
            return Err(bad("count", "there must be at least 2 hinges: the spacing divides by the count minus 1"));
        }
        if self.doors_per != 1 && self.doors_per != 2 {
            return Err(bad("doors_per", "doors per opening must be 1 or 2"));
        }
        if self.door_count() > MAX_DOORS {
            return Err(bad(
                "door_sets",
                format!("{} doors in one run is too many: at most {MAX_DOORS} at a time (split the job into runs)", self.door_count()),
            ));
        }

        // Sanity limits (the port README's), as warnings: the geometry still builds.
        let mut warnings = vec![];
        let spacing = |pl: Placement| self.spacing_for(pl);
        if spacing(self.placement_of(0)) < 0.0 {
            warnings.push(format!(
                "the corner distance leaves a negative hinge spacing: the hinges overlap past the door's {} edge",
                if matches!(self.placement_of(0), Placement::Left | Placement::Right) { "tall" } else { "wide" }
            ));
        }
        if self.corner_inset <= self.cup_dia / 2.0 + self.cup_set_back {
            warnings.push("the corner distance is within one cup of the door's end: the first cup pocket may reach past it".into());
        }
        if self.corner_inset <= self.screw_center / 2.0 + self.screw_dia / 2.0 {
            warnings.push("the corner distance is within one screw pair of the door's end: the screw holes may reach past it".into());
        }
        let cup_off = self.cup_off(self.placement);
        let across = if matches!(self.placement, Placement::Left | Placement::Right) { self.door_w() } else { self.door_h() };
        if cup_off + self.cup_dia / 2.0 > across {
            warnings.push("the door is too narrow across the hinges for the cup pocket: it breaks out of the far edge".into());
        }
        if self.cup_depth >= self.door_t {
            warnings.push("the cup pocket is as deep as the door: it comes out of the back".into());
        }
        if self.screw_depth_eff() >= self.door_t {
            warnings.push("the screw holes are as deep as the door: they come out of the back".into());
        }
        Ok(warnings)
    }

    /// One door's width: the opening plus both overlaps; with two doors per opening, the
    /// opening split in two leaves, each half the kerf taken off (the gadget's main loop).
    pub fn door_w(&self) -> f64 {
        if self.doors_per == 1 {
            self.frame_w + 2.0 * self.ov_side
        } else {
            self.frame_w * 0.5 - (self.ov_side + self.kerf * 0.5) + 2.0 * self.ov_side
        }
    }

    pub fn door_h(&self) -> f64 {
        self.frame_h + self.ov_top + self.ov_bot
    }

    pub fn door_count(&self) -> usize {
        self.door_sets * self.doors_per
    }

    /// Which edge door `i` is hinged on: with two doors per opening, the gadget forces a
    /// Left-then-Right pair per set; otherwise the form's placement.
    pub fn placement_of(&self, i: usize) -> Placement {
        if self.doors_per == 2 { if i.is_multiple_of(2) { Placement::Left } else { Placement::Right } } else { self.placement }
    }

    /// Hinge spacing along the hinged edge (the gadget's HingeCenters).
    pub fn spacing_for(&self, pl: Placement) -> f64 {
        let span = match pl {
            Placement::Left | Placement::Right => self.door_h(),
            Placement::Top | Placement::Bottom => self.door_w(),
        };
        (span - 2.0 * self.corner_inset) / (self.count as f64 - 1.0)
    }

    /// The cup centre's distance from the hinge edge, with the gadget's overlap term.
    pub fn cup_off(&self, pl: Placement) -> f64 {
        let overlap = match pl {
            Placement::Left | Placement::Right => self.ov_side,
            Placement::Top => self.ov_top,
            Placement::Bottom => self.ov_bot,
        };
        self.cup_set_back + self.cup_dia / 2.0 + overlap
    }

    /// The screw holes' depth, milled or drilled.
    pub fn screw_depth_eff(&self) -> f64 {
        self.screw_hole_depth
    }
}

/// One parameter the plan adds to the design.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamDecl {
    pub name: String,
    pub expression: String,
    /// The parameter's unit, when it has one apart from its expression (counts: none).
    pub unit: Option<String>,
}

/// What a run adds to the design.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub parameters: Vec<ParamDecl>,
    /// (command id, params), in timeline order.
    pub commands: Vec<(String, Value)>,
    pub doors: usize,
    pub hinges: usize,
    pub warnings: Vec<String>,
}

/// A number as an expression token: whole numbers bare, others to 6 decimals.
fn form_num(v: f64) -> String {
    if v == v.trunc() && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        let s = format!("{:.6}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// A length parameter's expression: the value in mm, written with its unit.
fn mm(v: f64) -> String {
    format!("{} mm", form_num(v))
}

const DOOR_H_EXPR: &str = "(EH_FrameH + EH_OvTop + EH_OvBot)";

/// The door width's expression, for the run's DoorsPer.
fn door_w_expr(spec: &Spec) -> String {
    if spec.doors_per == 1 { "(EH_FrameW + 2*EH_OvSide)".to_string() } else { "(EH_FrameW*0.5 + EH_OvSide - EH_DoorKerf*0.5)".to_string() }
}

/// Door `i`'s X offset: each door starts one door plus the part gap further on (the
/// gadget's DrawDoor returns pt2 + PartGap).
fn door_x_str(spec: &Spec, i: usize) -> String {
    if i == 0 { "0".to_string() } else { format!("({i})*({} + EH_PartGap)", door_w_expr(spec)) }
}

fn door_x(spec: &Spec, i: usize) -> Value {
    json!(from_corner(spec.corner.0, "EH_JobX", door_x_str(spec, i)))
}

/// An expression moved to the job's corner: from the parameter `corner`, which the design has only
/// when the job's corner is not at 0 along that axis (`at`).
fn from_corner(at: f64, corner: &str, expr: String) -> String {
    if at == 0.0 { expr } else { format!("{corner} + ({expr})") }
}

/// A door-local X coordinate as this door's world X: doors run along X.
fn world_x_str(spec: &Spec, i: usize, local: &str) -> String {
    let x = if i == 0 { local.to_string() } else { format!("{} + ({local})", door_x_str(spec, i)) };
    from_corner(spec.corner.0, "EH_JobX", x)
}

/// A door-local Y coordinate as its world Y: every door's bottom edge is at the job's corner. Z
/// is the world's already.
fn world_y_str(spec: &Spec, local: &str) -> String {
    from_corner(spec.corner.1, "EH_JobY", local.to_string())
}

fn world_x(spec: &Spec, i: usize, local: &str) -> Value {
    json!(world_x_str(spec, i, local))
}

/// One hinge's geometry as expressions: the cup centre, the two screw-hole centres, the
/// pattern's direction and spacing. All door-local; the pattern walks them from the first.
struct HingeExprs {
    cup: (String, String),
    screw_a: (String, String),
    screw_b: (String, String),
    dir1: [i32; 3],
    spacing: String,
}

/// The cup centre's distance from the hinge edge, as an expression (with the overlap).
fn cup_off_expr(overlap: &str) -> String {
    format!("(EH_CupSetBack + EH_CupDia/2 + {overlap})")
}

fn hinge_exprs(spec: &Spec, pl: Placement) -> HingeExprs {
    let dw = door_w_expr(spec);
    let spacing = |span: &str| format!("(({span}) - 2*EH_CornerInset)/(EH_Count - 1)");
    match pl {
        // Hinges up the left edge, from CornerDistance above the bottom-left corner.
        Placement::Left => {
            let cx = cup_off_expr("EH_OvSide");
            let sx = format!("({cx} + EH_ScrewSetBack)");
            HingeExprs {
                cup: (cx, "EH_CornerInset".into()),
                screw_a: (sx.clone(), "(EH_CornerInset - EH_ScrewCenter/2)".into()),
                screw_b: (sx, "(EH_CornerInset + EH_ScrewCenter/2)".into()),
                dir1: [0, 1, 0],
                spacing: spacing(DOOR_H_EXPR),
            }
        }
        // Hinges up the right edge, from CornerDistance above the bottom-right corner.
        Placement::Right => {
            let cx = cup_off_expr("EH_OvSide");
            let px = format!("({dw}) - {cx}");
            HingeExprs {
                cup: (px.clone(), "EH_CornerInset".into()),
                screw_a: (format!("{px} - EH_ScrewSetBack"), "(EH_CornerInset - EH_ScrewCenter/2)".into()),
                screw_b: (format!("{px} - EH_ScrewSetBack"), "(EH_CornerInset + EH_ScrewCenter/2)".into()),
                dir1: [0, 1, 0],
                spacing: spacing(DOOR_H_EXPR),
            }
        }
        // Hinges along the top edge, from CornerDistance left of the top-right corner.
        Placement::Top => {
            let cy = format!("({DOOR_H_EXPR}) - {}", cup_off_expr("EH_OvTop"));
            let hx = format!("({dw}) - EH_CornerInset");
            HingeExprs {
                cup: (hx.clone(), cy.clone()),
                screw_a: (format!("{hx} - EH_ScrewCenter/2"), format!("{cy} - EH_ScrewSetBack")),
                screw_b: (format!("{hx} + EH_ScrewCenter/2"), format!("{cy} - EH_ScrewSetBack")),
                dir1: [-1, 0, 0],
                spacing: spacing(&dw),
            }
        }
        // Hinges along the bottom edge, from CornerDistance right of the bottom-left corner.
        Placement::Bottom => {
            let cy = cup_off_expr("EH_OvBot");
            HingeExprs {
                cup: ("EH_CornerInset".into(), cy.clone()),
                screw_a: ("(EH_CornerInset - EH_ScrewCenter/2)".into(), format!("{cy} + EH_ScrewSetBack")),
                screw_b: ("(EH_CornerInset + EH_ScrewCenter/2)".into(), format!("{cy} + EH_ScrewSetBack")),
                dir1: [1, 0, 0],
                spacing: spacing(&dw),
            }
        }
    }
}

/// The plan for a checked spec: the parameters, then one door at a time — its panel, its
/// cup and screw holes cut into it, and the pattern that walks them up the hinged edge.
pub fn plan(spec: &Spec, warnings: Vec<String>) -> Plan {
    let mut parameters: Vec<ParamDecl> = vec![];
    let p = |name: &str, v: f64, out: &mut Vec<ParamDecl>| {
        out.push(ParamDecl { name: format!("EH_{name}"), expression: mm(v), unit: None });
    };
    p("FrameW", spec.frame_w, &mut parameters);
    p("FrameH", spec.frame_h, &mut parameters);
    p("OvSide", spec.ov_side, &mut parameters);
    p("OvTop", spec.ov_top, &mut parameters);
    p("OvBot", spec.ov_bot, &mut parameters);
    p("DoorT", spec.door_t, &mut parameters);
    parameters.push(ParamDecl { name: "EH_Count".into(), expression: form_num(spec.count as f64), unit: Some(String::new()) });
    p("CornerInset", spec.corner_inset, &mut parameters);
    p("PartGap", spec.part_gap, &mut parameters);
    p("DoorKerf", spec.kerf, &mut parameters);
    for (name, at) in [("JobX", spec.corner.0), ("JobY", spec.corner.1)] {
        if at != 0.0 {
            p(name, at, &mut parameters);
        }
    }
    p("CupDia", spec.cup_dia, &mut parameters);
    p("CupDepth", spec.cup_depth, &mut parameters);
    p("CupSetBack", spec.cup_set_back, &mut parameters);
    p("ScrewCenter", spec.screw_center, &mut parameters);
    p("ScrewDia", spec.screw_dia, &mut parameters);
    p("ScrewDepth", spec.screw_hole_depth, &mut parameters);
    p("ScrewSetBack", spec.screw_set_back, &mut parameters);

    // The screw holes' depth expression, in either mode.
    let sd = "EH_ScrewDepth";

    let mut commands = vec![];
    for i in 0..spec.door_count() {
        let n = i + 1;
        let body = format!("EH_Door_{n}");
        let hx = hinge_exprs(spec, spec.placement_of(i));

        commands.push((
            "solid.box".into(),
            json!({
                "name": format!("EH_DoorBox_{n}"),
                "body_name": body,
                "length": door_w_expr(spec),
                "width": DOOR_H_EXPR,
                "height": "EH_DoorT",
                // Top face on the XY plane: the routing job's material top.
                "corner": [door_x(spec, i), world_y_str(spec, "0"), "-EH_DoorT"],
            }),
        ));
        // The cup pocket: its base CupDepth below the door's top face (Z 0), 2 mm proud of it.
        commands.push((
            "solid.cylinder".into(),
            json!({
                "name": format!("EH_Cup_{n}"),
                "diameter": "EH_CupDia",
                "height": "(EH_CupDepth + 2)",
                "base": [world_x(spec, i, &hx.cup.0), json!(world_y_str(spec, &hx.cup.1)), "-EH_CupDepth"],
                "operation": "cut",
                "targets": [body],
            }),
        ));
        for (s, (sx, sy)) in [("A", &hx.screw_a), ("B", &hx.screw_b)] {
            commands.push((
                "solid.cylinder".into(),
                json!({
                    "name": format!("EH_Screw{s}_{n}"),
                    "diameter": "EH_ScrewDia",
                    "height": format!("({sd} + 2)"),
                    "base": [world_x(spec, i, sx), json!(world_y_str(spec, sy)), format!("-{sd}")],
                    "operation": "cut",
                    "targets": [body],
                }),
            ));
        }
        commands.push((
            "solid.pattern.rectangular".into(),
            json!({
                "name": format!("EH_Hinges_{n}"),
                "features": [format!("EH_Cup_{n}"), format!("EH_ScrewA_{n}"), format!("EH_ScrewB_{n}")],
                "dir1": hx.dir1,
                "count1": "EH_Count",
                "spacing1": hx.spacing,
            }),
        ));
    }

    Plan { parameters, commands, doors: spec.door_count(), hinges: spec.door_count() * spec.count, warnings }
}

/// One circle of a toolpath sketch: its centre and radius as expressions over the design's
/// parameters, so the circles follow the doors when the parameters are edited.
pub struct SketchCircle {
    pub x: String,
    pub y: String,
    pub r: String,
}

/// The `k`-th copy of a point the 3D pattern walks: the seed, then `k` spacings along the
/// pattern's direction (its component is ±1 on one axis, 0 on the other).
fn walk(seed: &str, k: usize, dir_comp: i32, spacing: &str) -> String {
    if k == 0 {
        return seed.to_string();
    }
    let sign = if dir_comp > 0 { '+' } else { '-' };
    format!("({seed} {sign} {k}*({spacing}))")
}

/// The toolpath sketches' circles, every door and every hinge together, as the gadget draws
/// its layers: the cup pockets in one sketch, the screw holes in the other. The pattern
/// copies exist only in the 3D features, so the sketches draw each copy out: a centre is
/// the hinge's world position (the door's X shift folded in), a radius half its hole's
/// diameter.
pub fn sketch_circles(spec: &Spec) -> (Vec<SketchCircle>, Vec<SketchCircle>) {
    let mut cups = vec![];
    let mut screws = vec![];
    for i in 0..spec.door_count() {
        let hx = hinge_exprs(spec, spec.placement_of(i));
        let (dx, dy) = (hx.dir1[0], hx.dir1[1]);
        for k in 0..spec.count {
            let cup_x = if dx != 0 { world_x_str(spec, i, &walk(&hx.cup.0, k, dx, &hx.spacing)) } else { world_x_str(spec, i, &hx.cup.0) };
            let cup_y = if dy != 0 { walk(&hx.cup.1, k, dy, &hx.spacing) } else { hx.cup.1.clone() };
            cups.push(SketchCircle { x: cup_x, y: world_y_str(spec, &cup_y), r: "(EH_CupDia/2)".into() });
            for (sx, sy) in [&hx.screw_a, &hx.screw_b] {
                let x = if dx != 0 { world_x_str(spec, i, &walk(sx, k, dx, &hx.spacing)) } else { world_x_str(spec, i, sx) };
                let y = if dy != 0 { walk(sy, k, dy, &hx.spacing) } else { sy.clone() };
                screws.push(SketchCircle { x, y: world_y_str(spec, &y), r: "(EH_ScrewDia/2)".into() });
            }
        }
    }
    (cups, screws)
}

/// Each door's outline, for the Hinge Door Profile toolpath: its two opposite corners
/// `(x0, y0, x1, y1)` as expressions over the design's parameters, so the outlines follow the
/// doors. Doors run along X from the job's corner, each one door plus a part gap further on.
pub fn door_outlines(spec: &Spec) -> Vec<[String; 4]> {
    (0..spec.door_count())
        .map(|i| {
            let x0 = door_x_str(spec, i);
            let x1 = if i == 0 { door_w_expr(spec) } else { format!("{x0} + {}", door_w_expr(spec)) };
            let x = |x: String| from_corner(spec.corner.0, "EH_JobX", x);
            [x(x0), world_y_str(spec, "0"), x(x1), world_y_str(spec, DOOR_H_EXPR)]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The form sends every field's default as if typed: in inches, a default with no unit would
    /// be read as inches.
    #[test]
    fn the_forms_defaults_are_the_same_door_in_either_unit() {
        let manifest: Value = serde_json::from_str(include_str!("../plugin.json")).unwrap();
        let fields = manifest["runtime"]["entries"][0]["input_schema"]["properties"].as_object().unwrap();
        for units in ["mm", "in"] {
            let mut form: serde_json::Map<String, Value> =
                fields.iter().filter_map(|(k, f)| f.get("default").map(|d| (k.clone(), d.clone()))).collect();
            form.insert("units".into(), json!(units));
            let sent = Spec::from_form(&Value::Object(form)).unwrap();
            let none = Spec::from_form(&json!({})).unwrap();
            assert_eq!(sent.inches, units == "in");
            // The units are only for the reply: every size is the same.
            let sent = Spec { inches: none.inches, ..sent };
            assert_eq!(format!("{sent:?}"), format!("{none:?}"), "{units}");
        }
    }
    use std::collections::HashMap;

    // ------------------------------------------------- a tiny expression evaluator ----
    // Enough for the expressions the plan emits: identifiers, numbers, + - * / and
    // parentheses. The tests evaluate the emitted geometry with it and compare with
    // analytic values, so a wrong sign or the wrong overlap term fails here.

    fn tokenize(s: &str) -> Vec<String> {
        let mut toks = vec![];
        let mut cur = String::new();
        let mut chars = s.chars().peekable();
        for c in chars.by_ref() {
            if c.is_ascii_alphanumeric() || c == '_' {
                cur.push(c);
            } else if c.is_ascii_digit() || c == '.' {
                // A number may have started already (a leading digit); keep going.
                cur.push(c);
            } else {
                if !cur.is_empty() {
                    toks.push(std::mem::take(&mut cur));
                }
                if !c.is_whitespace() {
                    toks.push(c.to_string());
                }
            }
        }
        if !cur.is_empty() {
            toks.push(cur);
        }
        // Split glued numbers like "19mm" never occur; identifiers and numbers stay apart.
        toks
    }

    struct Ev<'a> {
        toks: Vec<String>,
        pos: usize,
        params: &'a HashMap<String, f64>,
    }

    impl<'a> Ev<'a> {
        fn peek(&self) -> Option<&str> {
            self.toks.get(self.pos).map(|t| t.as_str())
        }
        fn eat(&mut self, t: &str) -> bool {
            if self.peek() == Some(t) {
                self.pos += 1;
                true
            } else {
                false
            }
        }
        fn expr(&mut self) -> f64 {
            let mut v = self.term();
            while let Some(op) = self.peek() {
                if op == "+" {
                    self.pos += 1;
                    v += self.term();
                } else if op == "-" {
                    self.pos += 1;
                    v -= self.term();
                } else {
                    break;
                }
            }
            v
        }
        fn term(&mut self) -> f64 {
            let mut v = self.factor();
            while let Some(op) = self.peek() {
                if op == "*" {
                    self.pos += 1;
                    v *= self.factor();
                } else if op == "/" {
                    self.pos += 1;
                    v /= self.factor();
                } else {
                    break;
                }
            }
            v
        }
        fn factor(&mut self) -> f64 {
            if self.eat("-") {
                return -self.factor();
            }
            if self.eat("(") {
                let v = self.expr();
                assert!(self.eat(")"), "unbalanced parentheses");
                return v;
            }
            let t = match self.toks.get(self.pos) {
                Some(t) => t.clone(),
                None => panic!("unexpected end of expression"),
            };
            self.pos += 1;
            if let Ok(n) = t.parse::<f64>() { n } else { *self.params.get(&t).unwrap_or_else(|| panic!("unknown parameter {t}")) }
        }
    }

    fn eval(expr: &str, params: &HashMap<String, f64>) -> f64 {
        let mut ev = Ev { toks: tokenize(expr), pos: 0, params };
        let v = ev.expr();
        assert_eq!(ev.pos, ev.toks.len(), "trailing tokens in {expr}");
        v
    }

    /// A point [x,y,z] whose components are numbers or expressions.
    fn eval_point(v: &Value, params: &HashMap<String, f64>) -> [f64; 3] {
        let a = v.as_array().expect("a point");
        let mut out = [0.0; 3];
        for (i, c) in a.iter().enumerate() {
            out[i] = match c {
                Value::String(s) => eval(s, params),
                other => other.as_f64().expect("a number or expression"),
            };
        }
        out
    }

    /// A job whose corner is elsewhere moves the doors, their holes and the toolpaths' drawings,
    /// all by as much.
    #[test]
    fn everything_moves_with_the_jobs_corner() {
        for placement in Placement::ALL {
            let s = Spec::from_form(&json!({"door_sets": 1, "doors_per": 2, "placement": placement})).unwrap();
            let moved = Spec { corner: (50.0, -30.0), ..s.clone() };
            let (a, b) = (plan(&s, vec![]), plan(&moved, vec![]));
            let (pa, pb) = (param_values(&a), param_values(&b));
            assert!(!pa.contains_key("EH_JobX"), "no parameter for a corner at the origin");
            let mut points = 0;
            for ((_, ca), (_, cb)) in a.commands.iter().zip(&b.commands) {
                for key in ["corner", "base"] {
                    if ca[key].is_array() {
                        let (qa, qb) = (eval_point(&ca[key], &pa), eval_point(&cb[key], &pb));
                        let d = [qb[0] - qa[0], qb[1] - qa[1], qb[2] - qa[2]];
                        assert!((d[0] - 50.0).abs() < 1e-9 && (d[1] + 30.0).abs() < 1e-9 && d[2].abs() < 1e-9, "{ca} {cb}");
                        points += 1;
                    }
                }
            }
            // Two doors, each a box, a cup and two screws.
            assert_eq!(points, 8);
            let circles = |s: &Spec, p: &HashMap<String, f64>| {
                let (cups, screws) = sketch_circles(s);
                cups.iter().chain(&screws).map(|c| (eval(&c.x, p), eval(&c.y, p))).collect::<Vec<_>>()
            };
            for ((xa, ya), (xb, yb)) in circles(&s, &pa).into_iter().zip(circles(&moved, &pb)) {
                assert!((xb - xa - 50.0).abs() < 1e-9 && (yb - ya + 30.0).abs() < 1e-9);
            }
            for (oa, ob) in door_outlines(&s).iter().zip(door_outlines(&moved)) {
                for (k, by) in [50.0, -30.0, 50.0, -30.0].into_iter().enumerate() {
                    assert!((eval(&ob[k], &pb) - eval(&oa[k], &pa) - by).abs() < 1e-9);
                }
            }
        }
    }

    /// The plan's parameters as values (mm and counts).
    fn param_values(plan: &Plan) -> HashMap<String, f64> {
        let mut m = HashMap::new();
        for d in &plan.parameters {
            let e = d.expression.strip_suffix(" mm").unwrap_or(&d.expression);
            m.insert(d.name.clone(), e.parse().expect("a plain number"));
        }
        m
    }

    /// The volume the plan's commands produce, analytically: each door panel, minus every
    /// cup and screw pocket — the patterned copies included — assuming (as the tests' sane
    /// inputs guarantee) every pocket is whole inside its door and clear of the others.
    fn volume_of(plan: &Plan) -> f64 {
        let params = param_values(plan);
        // What each cut cylinder removes, by name.
        let mut cuts: HashMap<String, f64> = HashMap::new();
        let mut vol = 0.0;
        for (cmd, p) in &plan.commands {
            match cmd.as_str() {
                "solid.box" => {
                    vol += eval(p["length"].as_str().unwrap(), &params)
                        * eval(p["width"].as_str().unwrap(), &params)
                        * eval(p["height"].as_str().unwrap(), &params);
                }
                "solid.cylinder" => {
                    let r = eval(p["diameter"].as_str().unwrap(), &params) / 2.0;
                    let z = eval_point(&p["base"], &params)[2];
                    // The door's top face is Z 0.
                    let depth = (-z).clamp(0.0, params["EH_DoorT"]);
                    let v = std::f64::consts::PI * r * r * depth;
                    cuts.insert(p["name"].as_str().unwrap().into(), v);
                    vol -= v;
                }
                "solid.pattern.rectangular" => {
                    let count = eval(p["count1"].as_str().unwrap(), &params);
                    let extra = count - 1.0;
                    for f in p["features"].as_array().unwrap() {
                        vol -= extra * cuts[f.as_str().unwrap()];
                    }
                }
                other => panic!("unexpected command {other}"),
            }
        }
        vol
    }

    /// The base point of the named cylinder, in world coordinates.
    fn base_of(plan: &Plan, name: &str) -> [f64; 3] {
        let params = param_values(plan);
        for (_, p) in &plan.commands {
            if p["name"].as_str() == Some(name) {
                return eval_point(&p["base"], &params);
            }
        }
        panic!("no feature {name}");
    }

    /// Every cup and screw hole — the pattern's copies included — must sit whole inside
    /// its door: a pocket outside the door cuts nothing, and the volume would silently be
    /// wrong. This catches an offset applied to the wrong axis.
    fn assert_pockets_inside(plan: &Plan) {
        let params = param_values(plan);
        let mut doors: Vec<(f64, f64, f64, f64)> = vec![];
        let mut cylinders: Vec<(String, String, f64, (f64, f64))> = vec![];
        // Bodies, spacing, angle and count of each pattern.
        type Pattern = (Vec<String>, (f64, f64), f64, usize);
        let mut patterns: Vec<Pattern> = vec![];
        for (cmd, p) in &plan.commands {
            match cmd.as_str() {
                "solid.box" => {
                    let c = eval_point(&p["corner"], &params);
                    doors.push((c[0], c[1], eval(p["length"].as_str().unwrap(), &params), eval(p["width"].as_str().unwrap(), &params)));
                }
                "solid.cylinder" => {
                    let b = eval_point(&p["base"], &params);
                    cylinders.push((
                        p["name"].as_str().unwrap().to_string(),
                        p["targets"][0].as_str().unwrap().to_string(),
                        eval(p["diameter"].as_str().unwrap(), &params) / 2.0,
                        (b[0], b[1]),
                    ));
                }
                "solid.pattern.rectangular" => {
                    let d = p["dir1"].as_array().unwrap();
                    patterns.push((
                        p["features"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect(),
                        (d[0].as_f64().unwrap(), d[1].as_f64().unwrap()),
                        eval(p["spacing1"].as_str().unwrap(), &params),
                        eval(p["count1"].as_str().unwrap(), &params) as usize,
                    ));
                }
                _ => {}
            }
        }
        assert_eq!(doors.len(), cylinders.len() / 3, "one box per door, three cuts per hinge");
        for (name, body, r, (bx, by)) in &cylinders {
            let di = body.rsplit('_').next().unwrap().parse::<usize>().unwrap() - 1;
            let (x0, y0, l, w) = doors[di];
            let mut pts = vec![(*bx, *by)];
            for (feats, dir, spacing, count) in &patterns {
                if feats.contains(name) {
                    for k in 1..*count {
                        pts.push((bx + k as f64 * dir.0 * spacing, by + k as f64 * dir.1 * spacing));
                    }
                }
            }
            for (x, y) in pts {
                assert!(
                    x - r >= x0 && x + r <= x0 + l && y - r >= y0 && y + r <= y0 + w,
                    "{name} copy at ({x}, {y}) r {r} outside {body} at ({x0}, {y0}) {l}x{w}"
                );
            }
        }
    }

    fn default_spec() -> Spec {
        Spec::from_form(&json!({})).unwrap()
    }

    fn default_plan() -> Plan {
        let spec = default_spec();
        let warnings = spec.check().unwrap();
        plan(&spec, warnings)
    }

    // ------------------------------------------------------------------- geometry ----

    const PI: f64 = std::f64::consts::PI;

    #[test]
    fn the_defaults_build_the_verified_design() {
        // The port README's verified default: 482 x 732 x 19 panel, 2 hinges up the left
        // edge, volume 6,676,027.26 mm³.
        let plan = default_plan();
        assert_pockets_inside(&plan);
        let v = volume_of(&plan);
        let panel = 482.0 * 732.0 * 19.0;
        let cups = 2.0 * PI * 17.5 * 17.5 * 13.0;
        let screws = 4.0 * PI * 4.0 * 4.0 * 13.0;
        assert!((v - (panel - cups - screws)).abs() < 1e-6, "{v}");
        assert!((v - 6_676_027.263_4).abs() < 1e-3, "README's verified volume: {v}");
        assert_eq!(plan.doors, 1);
        assert_eq!(plan.hinges, 2);
    }

    #[test]
    fn the_cup_carries_the_gadgets_overlap_term() {
        // DrawHingeHole: cup centre = CupSetBack + CupRadius + OverlapSide inboard of the
        // hinge edge — 6.35 + 17.5 + 16 = 39.85 from the door's left edge, not 23.85.
        let b = base_of(&default_plan(), "EH_Cup_1");
        assert!((b[0] - 39.85).abs() < 1e-9, "{}", b[0]);
        assert!((b[1] - 88.9).abs() < 1e-9);
        // The second hinge one spacing up: (732 - 2*88.9)/(2 - 1) = 554.2.
        assert!((default_spec().spacing_for(Placement::Left) - 554.2).abs() < 1e-9);
        // Screws: ScrewSetBack further in, ScrewCenter apart across the hinge line.
        let a = base_of(&default_plan(), "EH_ScrewA_1");
        let c = base_of(&default_plan(), "EH_ScrewB_1");
        assert!((a[0] - (39.85 + 17.5)).abs() < 1e-9);
        assert!((a[1] - (88.9 - 22.5)).abs() < 1e-9);
        assert!((c[1] - (88.9 + 22.5)).abs() < 1e-9);
    }

    #[test]
    fn inset_doors_lose_the_overlap_term() {
        // With no overlay the cup sits at the clean 6.35 + 17.5 = 23.85 from the edge;
        // the pockets stay whole and clear, so only the panel's size changes.
        let spec = Spec::from_form(&json!({ "ov_side": 0, "ov_top": 0, "ov_bot": 0 })).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        let b = base_of(&plan, "EH_Cup_1");
        assert!((b[0] - 23.85).abs() < 1e-9, "{}", b[0]);
        let expected = 450.0 * 700.0 * 19.0 - 2.0 * PI * 17.5 * 17.5 * 13.0 - 4.0 * PI * 4.0 * 4.0 * 13.0;
        assert!((volume_of(&plan) - expected).abs() < 1e-6, "{}", volume_of(&plan));
    }

    #[test]
    fn two_doors_per_opening_split_the_width_and_mirror_the_hinges() {
        // The gadget's pair: each leaf FrameW*0.5 - (OvSide + Kerf/2) + 2*OvSide wide,
        // hinged Left then Right, one PartGap apart.
        let spec = Spec::from_form(&json!({ "doors_per": 2 })).unwrap();
        assert!((spec.door_w() - 239.4125).abs() < 1e-9, "{}", spec.door_w());
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        assert_eq!(plan.doors, 2);
        let leaf = 239.4125;
        let panel = leaf * 732.0 * 19.0;
        let expected = 2.0 * panel - 4.0 * PI * 17.5 * 17.5 * 13.0 - 8.0 * PI * 4.0 * 4.0 * 13.0;
        assert!((volume_of(&plan) - expected).abs() < 1e-6, "{}", volume_of(&plan));
        // Door 2 starts one door plus the gap on: 239.4125 + 38.1 = 277.5125, and its
        // hinges keep their door-local Y (the door offset is X only).
        let b2 = base_of(&plan, "EH_Cup_2");
        assert!((b2[0] - (277.5125 + leaf - 39.85)).abs() < 1e-9, "{}", b2[0]);
        assert!((b2[1] - 88.9).abs() < 1e-9, "{}", b2[1]);
        // The left door's cup is near its left edge; the right door's near its right.
        let b1 = base_of(&plan, "EH_Cup_1");
        assert!((b1[0] - 39.85).abs() < 1e-9);
    }

    #[test]
    fn door_sets_lay_doors_side_by_side() {
        let spec = Spec::from_form(&json!({ "door_sets": 2 })).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        assert_eq!(plan.doors, 2);
        let box2 = plan.commands.iter().find(|(c, p)| c == "solid.box" && p["name"] == "EH_DoorBox_2").unwrap();
        let x = eval(box2.1["corner"][0].as_str().unwrap(), &param_values(&plan));
        assert!((x - (482.0 + 38.1)).abs() < 1e-9, "{x}");
        let expected = 2.0 * (482.0 * 732.0 * 19.0) - 2.0 * (2.0 * PI * 17.5 * 17.5 * 13.0 + 4.0 * PI * 4.0 * 4.0 * 13.0);
        assert!((volume_of(&plan) - expected).abs() < 1e-6);
    }

    #[test]
    fn top_placement_runs_the_hinges_along_the_top_edge() {
        let spec = Spec::from_form(&json!({ "placement": "Top", "ov_side": 0, "ov_top": 0, "ov_bot": 0 })).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        // Door 450 x 700; first hinge CornerDistance left of the top-right corner.
        let b = base_of(&plan, "EH_Cup_1");
        assert!((b[0] - (450.0 - 88.9)).abs() < 1e-9, "{}", b[0]);
        assert!((b[1] - (700.0 - 23.85)).abs() < 1e-9, "{}", b[1]);
        // Screws below the cup centre (inboard of the top edge), ScrewCenter apart in X.
        let a = base_of(&plan, "EH_ScrewA_1");
        assert!((a[0] - (450.0 - 88.9 - 22.5)).abs() < 1e-9);
        assert!((a[1] - (700.0 - 23.85 - 17.5)).abs() < 1e-9);
        // The pattern walks left: spacing (450 - 2*88.9)/(2 - 1) = 272.2.
        let pat = plan.commands.iter().find(|(c, _)| c == "solid.pattern.rectangular").unwrap();
        assert_eq!(pat.1["dir1"], json!([-1, 0, 0]));
        let spacing = eval(pat.1["spacing1"].as_str().unwrap(), &param_values(&plan));
        assert!((spacing - 272.2).abs() < 1e-9);
    }

    #[test]
    fn bottom_placement_hinges_run_along_the_bottom_edge() {
        let spec = Spec::from_form(&json!({ "placement": "Bottom", "ov_side": 0, "ov_top": 0, "ov_bot": 0 })).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        let b = base_of(&plan, "EH_Cup_1");
        assert!((b[0] - 88.9).abs() < 1e-9);
        assert!((b[1] - 23.85).abs() < 1e-9, "{}", b[1]);
        let a = base_of(&plan, "EH_ScrewA_1");
        assert!((a[1] - (23.85 + 17.5)).abs() < 1e-9);
        let pat = plan.commands.iter().find(|(c, _)| c == "solid.pattern.rectangular").unwrap();
        assert_eq!(pat.1["dir1"], json!([1, 0, 0]));
    }

    #[test]
    fn drilling_screws_gives_them_their_own_depth() {
        let spec = Spec::from_form(&json!({ "screw_mode": "Drilling", "screw_depth": 20, "cup_depth": 13 })).unwrap();
        assert!((spec.screw_depth_eff() - 20.0).abs() < 1e-9);
        let plan = plan(&spec, spec.check().unwrap());
        assert_pockets_inside(&plan);
        let s = plan.commands.iter().find(|(c, p)| c == "solid.cylinder" && p["name"] == "EH_ScrewA_1").unwrap();
        assert_eq!(s.1["height"], json!("(EH_ScrewDepth + 2)"));
        assert_eq!(s.1["base"][2], json!("-EH_ScrewDepth"));
    }

    #[test]
    fn door_outlines_are_the_door_boxes() {
        // Three sets of pairs: six doors, Left/Right, one part gap apart.
        let spec = Spec::from_form(&json!({ "doors_per": "2", "door_sets": "3" })).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        let params = param_values(&plan);
        let boxes: Vec<&Value> = plan.commands.iter().filter(|(c, _)| c == "solid.box").map(|(_, p)| p).collect();
        let outlines = door_outlines(&spec);
        assert_eq!(outlines.len(), 6);
        assert_eq!(boxes.len(), 6);
        for (b, o) in boxes.iter().zip(&outlines) {
            let c = eval_point(&b["corner"], &params);
            let (w, h) = (eval(b["length"].as_str().unwrap(), &params), eval(b["width"].as_str().unwrap(), &params));
            let e: Vec<f64> = o.iter().map(|x| eval(x, &params)).collect();
            assert!((e[0] - c[0]).abs() < 1e-9 && (e[1] - c[1]).abs() < 1e-9, "{o:?}");
            assert!((e[2] - (c[0] + w)).abs() < 1e-9 && (e[3] - (c[1] + h)).abs() < 1e-9, "{o:?}");
        }
    }

    #[test]
    fn pocketed_screws_take_the_screw_depth_too() {
        let spec = Spec::from_form(&json!({ "screw_depth": 10, "cup_depth": 13 })).unwrap();
        assert_eq!(spec.screw_mode, ScrewMode::Pocketing);
        assert!((spec.screw_depth_eff() - 10.0).abs() < 1e-9, "not the cup's depth, as the gadget has it");
        let plan = plan(&spec, spec.check().unwrap());
        let s = plan.commands.iter().find(|(c, p)| c == "solid.cylinder" && p["name"] == "EH_ScrewA_1").unwrap();
        assert_eq!(s.1["base"][2], json!("-EH_ScrewDepth"));
    }

    #[test]
    fn the_doors_top_face_is_the_xy_plane() {
        let spec = Spec::from_form(&json!({})).unwrap();
        let plan = plan(&spec, spec.check().unwrap());
        let params = param_values(&plan);
        let door = plan.commands.iter().find(|(c, _)| c == "solid.box").unwrap();
        let corner = eval_point(&door.1["corner"], &params);
        assert!((corner[2] + 19.0).abs() < 1e-9, "bottom at -T: {}", corner[2]);
        assert!((corner[2] + eval(door.1["height"].as_str().unwrap(), &params)).abs() < 1e-9, "top at 0");
        assert!((base_of(&plan, "EH_Cup_1")[2] + 13.0).abs() < 1e-9, "the cup goes 13 down from the top");
        assert!((base_of(&plan, "EH_ScrewA_1")[2] + 13.0).abs() < 1e-9);
    }

    // ----------------------------------------------------------------- validation ----

    /// A rejected value as the field it names, for the assertions below.
    fn rejected(p: Value) -> String {
        match Spec::from_form(&p).and_then(|s| s.check()) {
            Err(PluginError::InvalidInput(f)) => f.field,
            other => panic!("expected a rejected value, got {other:?}"),
        }
    }

    #[test]
    fn the_gadgets_validators_reject_bad_values() {
        assert_eq!(rejected(json!({ "count": 1 })), "count");
        assert_eq!(rejected(json!({ "count": 0 })), "count");
        assert_eq!(rejected(json!({ "count": 2.5 })), "count");
        assert_eq!(rejected(json!({ "frame_w": 40 })), "frame_w", "under 5 edge minimums");
        assert_eq!(rejected(json!({ "frame_h": 0 })), "frame_h");
        assert_eq!(rejected(json!({ "door_t": -1 })), "door_t");
        assert_eq!(rejected(json!({ "corner_inset": 5 })), "corner_inset", "under the edge minimum");
        assert_eq!(rejected(json!({ "cup_set_back": 0 })), "cup_set_back");
        assert_eq!(rejected(json!({ "cup_depth": 0 })), "cup_depth");
        assert_eq!(rejected(json!({ "screw_center": 0 })), "screw_center");
        assert_eq!(rejected(json!({ "doors_per": 3 })), "doors_per");
        assert_eq!(rejected(json!({ "door_sets": 0 })), "door_sets");
        assert_eq!(rejected(json!({ "door_kerf": -1 })), "door_kerf");
        assert_eq!(rejected(json!({ "door_sets": 21 })), "door_sets", "over the door cap");
        assert_eq!(rejected(json!({ "placement": "Middle" })), "placement");
        assert_eq!(rejected(json!({ "screw_mode": "Milling" })), "screw_mode");
        assert_eq!(rejected(json!({ "frame_w": "abc" })), "frame_w");
    }

    #[test]
    fn sanity_limits_warn_without_stopping() {
        let warn = |p: Value| {
            let s = Spec::from_form(&p).unwrap();
            s.check().unwrap()
        };
        let w = warn(json!({ "cup_depth": 25 }));
        assert!(w.iter().any(|s| s.contains("comes out of the back")), "{w:?}");
        let w = warn(json!({ "corner_inset": 15 }));
        assert!(w.iter().any(|s| s.contains("cup pocket may reach")), "{w:?}");
        // A corner distance past half the door leaves a negative hinge spacing.
        let w = warn(json!({ "corner_inset": 400 }));
        assert!(w.iter().any(|s| s.contains("hinges overlap")), "{w:?}");
        assert!(warn(json!({})).is_empty());
    }

    // -------------------------------------------------------------------- shape ----

    #[test]
    fn everything_it_makes_is_prefixed_and_parametric() {
        let plan = default_plan();
        for d in &plan.parameters {
            assert!(d.name.starts_with("EH_"), "{}", d.name);
        }
        assert_eq!(plan.parameters.len(), 17);
        for (cmd, p) in &plan.commands {
            assert!(p["name"].as_str().unwrap().starts_with("EH_"), "{cmd} {}", p);
            if cmd == "solid.cylinder" {
                assert_eq!(p["operation"], json!("cut"));
                let body = p["targets"][0].as_str().unwrap();
                assert!(body.starts_with("EH_Door_"), "{body}");
            }
            if cmd == "solid.pattern.rectangular" {
                assert_eq!(p["count1"], json!("EH_Count"), "the pattern follows the count parameter");
            }
        }
        // Every expression refers to parameters the plan adds (feature and body names, in
        // `name`/`body_name`/`targets`/`features`, are not parameters).
        let params: Vec<&str> = plan.parameters.iter().map(|d| d.name.as_str()).collect();
        fn exprs(v: &Value, out: &mut Vec<String>) {
            match v {
                Value::Object(o) => {
                    for (k, val) in o {
                        if matches!(k.as_str(), "name" | "body_name" | "targets" | "features") {
                            continue;
                        }
                        exprs(val, out);
                    }
                }
                Value::Array(a) => {
                    for x in a {
                        exprs(x, out);
                    }
                }
                Value::String(s) => out.push(s.clone()),
                _ => {}
            }
        }
        let mut found = vec![];
        for (_, p) in &plan.commands {
            exprs(p, &mut found);
        }
        for s in &found {
            let mut rest = s.as_str();
            while let Some(i) = rest.find("EH_") {
                let name: String = rest[i..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
                assert!(params.contains(&name.as_str()), "dangling reference {name} in {s}");
                rest = &rest[i + name.len()..];
            }
        }
    }

    #[test]
    fn inch_forms_build_the_same_doors() {
        // 24 x 30 in opening, 3/4 in door, in inches: the same doors as 609.6 x 762, 19.05.
        let spec = Spec::from_form(&json!({ "units": "in", "frame_w": 24, "frame_h": 30, "door_t": "3/4" })).unwrap();
        assert!((spec.frame_w - 609.6).abs() < 1e-9);
        assert!((spec.door_t - 19.05).abs() < 1e-9);
        let mm = Spec::from_form(&json!({ "frame_w": "609.6", "frame_h": "762", "door_t": "19.05" })).unwrap();
        assert!((spec.frame_w - mm.frame_w).abs() < 1e-9);
        assert!((spec.door_t - mm.door_t).abs() < 1e-9);
    }

    /// The toolpath sketches must draw exactly the holes the 3D features cut: every circle
    /// the pattern walks (base + k·spacing·dir) is a sketch circle, at the same radius, and
    /// no sketch circle matches nothing.
    #[test]
    fn sketch_circles_match_the_patterned_cuts() {
        for pl in Placement::ALL {
            for doors_per in [1, 2] {
                let spec = Spec::from_form(&json!({ "placement": pl, "doors_per": doors_per, "door_sets": 2 })).unwrap();
                let plan = plan(&spec, vec![]);
                let params = param_values(&plan);
                let (cups, screws) = sketch_circles(&spec);
                let pts = |cs: &[SketchCircle]| -> Vec<(f64, f64)> { cs.iter().map(|c| (eval(&c.x, &params), eval(&c.y, &params))).collect() };
                let cup_pts = pts(&cups);
                let screw_pts = pts(&screws);
                assert_eq!(cup_pts.len(), spec.door_count() * spec.count, "{pl}/{doors_per}");
                assert_eq!(screw_pts.len(), 2 * cup_pts.len());
                assert!(cups.iter().all(|c| (eval(&c.r, &params) - spec.cup_dia / 2.0).abs() < 1e-9));
                assert!(screws.iter().all(|c| (eval(&c.r, &params) - spec.screw_dia / 2.0).abs() < 1e-9));
                let mut used_cups = vec![false; cup_pts.len()];
                let mut used_screws = vec![false; screw_pts.len()];
                for (cmd, p) in &plan.commands {
                    if cmd != "solid.pattern.rectangular" {
                        continue;
                    }
                    let dir = (p["dir1"][0].as_i64().unwrap(), p["dir1"][1].as_i64().unwrap());
                    let spacing = eval(p["spacing1"].as_str().unwrap(), &params);
                    let count = eval(p["count1"].as_str().unwrap(), &params) as usize;
                    for f in p["features"].as_array().unwrap() {
                        let name = f.as_str().unwrap();
                        let base = base_of(&plan, name);
                        let (pool, used) = if name.starts_with("EH_Cup") { (&cup_pts, &mut used_cups) } else { (&screw_pts, &mut used_screws) };
                        for k in 0..count {
                            let px = base[0] + k as f64 * dir.0 as f64 * spacing;
                            let py = base[1] + k as f64 * dir.1 as f64 * spacing;
                            let idx = pool
                                .iter()
                                .position(|(x, y)| (*x - px).abs() < 1e-6 && (*y - py).abs() < 1e-6)
                                .unwrap_or_else(|| panic!("{pl}/{doors_per}: {name} copy {k} at ({px}, {py}) is no circle"));
                            used[idx] = true;
                        }
                    }
                }
                assert!(used_cups.iter().all(|u| *u), "{pl}/{doors_per}: a cup circle matches no cut");
                assert!(used_screws.iter().all(|u| *u), "{pl}/{doors_per}: a screw circle matches no cut");
            }
        }
    }

    /// Dumps plans as `solidcraft-cli run` scripts for end-to-end checks against the real
    /// engine (set EH_DUMP to a directory): `EH_DUMP=target/plans cargo test dump_plans`.
    #[test]
    fn dump_plans_for_the_cli() {
        let Ok(dir) = std::env::var("EH_DUMP") else { return };
        let cases = [
            ("default", json!({})),
            ("pair", json!({ "doors_per": 2 })),
            ("top", json!({ "placement": "Top", "ov_side": 0, "ov_top": 0, "ov_bot": 0 })),
            ("inset-4-hinges", json!({ "ov_side": 0, "ov_top": 0, "ov_bot": 0, "count": 4, "corner_inset": 100 })),
        ];
        for (name, form) in cases {
            let spec = Spec::from_form(&form).unwrap();
            let plan = plan(&spec, spec.check().unwrap());
            let mut commands = vec![];
            for d in &plan.parameters {
                let mut params = json!({ "name": d.name, "expression": d.expression });
                if let Some(u) = &d.unit {
                    params["unit"] = json!(u);
                }
                commands.push(json!({ "command": "parameters.add", "params": params }));
            }
            for (cmd, params) in &plan.commands {
                commands.push(json!({ "command": cmd, "params": params }));
            }
            std::fs::write(format!("{dir}/{name}.json"), json!({ "commands": commands }).to_string()).unwrap();
        }
    }
}
