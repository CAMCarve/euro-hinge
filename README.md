# CAMCarve Euro Hinge for SolidCraft

A SolidCraft port of JimAndI's **Easy Euro Hinge Maker v4.6** (the Vectric
Aspire `.vgadget`), and an **altered version** of it: see [NOTICE](NOTICE). Where the Aspire gadget draws 2D vectors on layers and builds
toolpaths, this version builds the **real 3D door**: a parametric panel with
hinge-cup pockets and screw holes already cut, ready for any CAM (or direct
export) — and, like the gadget's milling options, it can also write the holes
into the design as **routing toolpaths** in one shot, made by the design's own
routing commands.

There are two ways to run it, sharing one generator:

1. **The plugin** (primary): a SolidCraft Wasm plugin whose dialog is the
   gadget's form — enter the opening, the hinge spec and the layout, and the
   doors are built parametrically in the open design. Built with
   `tools/package.sh` into `dist/euro-hinge.zip`.
2. **The design file + CLI** (headless fallback): `headless/EuroHinge.sc`
   and `headless/build-euro-hinge.json` below, driven by `solidcraft-cli` with no app.

## The plugin

### Install

In SolidCraft: **Plugins → Install Plugin…** (or the plugin manager's install
from file), and choose `dist/euro-hinge.zip` (or the unpacked `dist/euro-hinge` folder).
Review the permissions: the document commands it uses (`solid.box`,
`solid.cylinder`, `solid.pattern.rectangular`, `parameters.add/list/delete`,
`timeline.delete`, `document.inspect`, `sketch.create`, `sketch.circle.center`,
`sketch.rectangle.two_point`, `sketch.finish`), and the routing commands it
uses to make the toolpaths (`routing.job_setup`, `routing.list`,
`routing.material.list`, `routing.library.list`,
`routing.tool.add/edit/delete`, `routing.toolpath.profile/pocket/drill/delete/regenerate`).
No folders, no network, no plugin group.

It appears under **Euro Hinge** in the ribbon and in the plugin menu.

### Using it

Click **Euro Hinge**, fill in the form and run. Every size takes the
form's units (mm or in), a fraction (`3/4`, `1 1/2`) or its own unit
(`19 mm`, `3/4 in`); a written unit always wins. The defaults are written in mm, so
they stay the same door when the units change. The form's sections:

| Section | Fields |
|---|---|
| Opening & Door | Units, Frame width/height, Overlap sides/top/bottom, Door thickness |
| Door Layout | Door sets, Doors per opening (1 or a pair), Part gap, Door kerf |
| Hinges | Placement (Left/Right/Top/Bottom), Hinge count, Corner distance, Edge minimum |
| Hinge Cup | Cup diameter, depth, set back |
| Screw Holes | Pocketing/Drilling, centres, diameter, depth, set back |
| Toolpaths | Create toolpaths (on by default), the job's material, cup pocket bit Ø, screw pocketing bit Ø, screw drill Ø, profile bit Ø, tabs per door |

What it builds, per door:

- One `EH_Door_n` panel: frame + overlaps (overlay door), thickness `DoorT`,
  its top face on the XY plane (Z 0 down to −`DoorT`) — the routing job's
  material top, so the pockets and the profile sit where they are cut — laid
  out side by side one part gap apart (`DoorSets`), or split into a
  Left-then-Right pair each half a kerf narrower (`Doors per opening = 2`).
- Per hinge: the cup pocket (`solid.cylinder`, cut) and two screw holes,
  patterned along the hinge edge (`solid.pattern.rectangular`, spacing
  `(edge − 2·CornerInset)/(count − 1)`), exactly as the gadget's
  `DrawDoor`/`DrawHingeHole` do — including its overlap term: the cup's centre
  is `CupSetBack + CupDia/2` past the door's overlap on the hinge edge.
- The screw holes go to the form's **Screw hole depth** in both modes:
  **Pocketing** mills them, **Drilling** drills them. (The gadget mills them to
  the cup's depth whatever its screw depth says; this port honours the field.)

Everything is driven by `EH_`-prefixed parameters (`EH_FrameW`, `EH_Count`,
…), so the doors stay parametric: change a parameter and the model rebuilds.
Running the plugin again **replaces** the doors it built last time (it deletes
its own `EH_` features and parameters first), so you can re-run it with
different numbers on the same design. It is capped at 20 doors per run, well
inside the plugin's 250-call budget.

The gadget's validators are errors (hinge count < 2, cup past the door end,
pocket through the back, …); the README's sanity limits (screws past the door
end, negative spacing, …) come back as warnings in the result, they don't stop
the build.

### Toolpaths (routing)

With **Create toolpaths** on — as the gadget's milling options are — the run
writes the toolpaths into the design's own routing job, by the native routing
commands:

- The circles are drawn as two sketches, `EH_HingeCups` and `EH_ScrewHoles`
  (every hinge of every door, as the gadget's layers are), and the doors'
  outlines as a third, `EH_DoorOutlines`; their positions and sizes are
  expressions over the `EH_` parameters, so they follow the doors.
- A design with no routing job gets one: material as big as the doors' bounding
  box, as thick as a door, its corner at 0, 0. A design that has a job keeps
  it: the doors are laid out from its corner, and its material grows only when
  they don't fit. When it is not as thick as the doors, neither is changed and
  the reply says what that means for cutting them out. The job's type and
  units are left as they are.
- The reply also says when the part gap is narrower than the profile bit, which
  would cut into the next door.
- The bits become the design's tools — `EH_CupBit`, `EH_ScrewBit` (pocketing)
  or `EH_DrillBit` (drilling), `EH_ProfileBit` — added when the design does
  not have them, edited to the form's diameters when it does. When such a bit has no cutting data for the job's
  material, it takes the speeds and feeds of the starter tool (the Tool Database's *Starter tools*
  library) of the same kind and size, and the V angle of a V-bit; the reply says which. Data you
  set is never replaced. Change the bit's size on a later run and copied numbers give way to the new
  size's, if a starter tool has them; numbers you set stay, and the reply says to check them.
- The **Material** field lists Routing's material database and starts on the job's
  material. Picking another one changes the job's material, for every toolpath in the design: the
  reply names the others it affects. Bits with no cutting data for the material are named in the
  form and in the reply, and G-code export refuses their toolpaths until the Tool Database has
  some. Another material's numbers are never used in their place.
- The plugin then writes the toolpaths over the whole sketches as their
  sources, in cutting order: **Hinge Hole Pocket** (pocket over the cups, to
  the cup depth, offset clearing, no ramp — the gadget's settings); **Milled
  Screw Holes** (pocket) or **Drilled Screw Holes** (drilling, pecking with
  full retracts), to the screw depth, following the Screw holes choice; then
  **Hinge Door Profile** (profile outside each door's outline, through its
  thickness, climb, with the form's tabs per door — none by default, as the
  gadget's). The gadget lists its door profile first; it comes last here, since
  cutting the doors free before pocketing them would leave the pockets to be
  cut in loose parts.
- They are ordinary routing toolpaths: computed and drawn by the design, with
  an up-to-date status, and editable from the Routing tab like one made from
  its own form — its tool, its sources, its tabs, all editable there.
- A re-run removes the toolpaths it made last time and makes its own again (a
  create refuses a name the job already holds); ones it no longer makes (the
  other screw mode's) are removed. Other toolpaths are left alone.
- With **Create toolpaths** off, a run stops and changes nothing while the
  design still has toolpaths from the last run: they cut the doors it would
  replace. Turn **Create toolpaths** on, or delete them first.
- The toolpaths are computed in one wait at the end of the run. A toolpath
  that fails to compute (a pocket deeper than the material, say) is reported
  in the warnings and left stale, not fatal — the doors and their pockets
  stand. Any other SolidCraft command that fails ends the whole run and undoes
  it, so the plugin checks its budget first rather than failing halfway.

If a layout's circles would run the run past the plugin's 250-call budget,
the doors are still built and a warning says the toolpaths were skipped, and
names any of the last run's that were removed.

Designs built by the earlier Carvepath-based plugin keep their Carvepath
toolpaths; the host's `routing.import_carvepath` migrates them into the job
(see the routing migration docs), and this plugin's re-run then takes over
from there.

### Building and testing it

```sh
cargo test                                  # the native tests: materials, form parsing, plan geometry, volumes, sketch circles, routing asks
./tools/package.sh                          # wasm component + manifest + tests -> dist/euro-hinge.zip
solidcraft-cli plugin test dist/euro-hinge.zip --require-cases
```

The package carries `tests/*.json`; `plugin test` installs it in a scratch
folder and runs each case on the real host with the app's limits. The cases
check the doors' volumes and the toolpaths' names, and that toolpaths off
makes none. **The host must have the routing commands** — SolidCraft 0.65.0
or newer; no such release is published yet, so run it against a routing
build's `solidcraft-cli`.

## The design file and CLI (headless fallback)

| File | What it is |
|---|---|
| `headless/EuroHinge.sc` | The parametric design (Left placement, one door, with the routing toolpaths). Open it in SolidCraft and edit parameters — the model rebuilds. |
| `headless/build-euro-hinge.json` | Standalone build script (like the gadget's Lua source): rebuilds from scratch at any size with `solidcraft-cli run`. |

The design's parameters mirror the gadget's registry defaults (inches converted),
under the `EH_` names the plugin gives them: `EH_FrameW` 450, `EH_FrameH` 700,
overlaps `EH_OvSide`/`EH_OvTop`/`EH_OvBot` 16/16/16, `EH_DoorT` 19, `EH_Count` 2,
`EH_CornerInset` 88.9, `EH_PartGap` 38.1, cup `EH_CupDia`/`EH_CupDepth`/
`EH_CupSetBack` 35/13/6.35, screws `EH_ScrewCenter`/`EH_ScrewDia`/`EH_ScrewDepth`/
`EH_ScrewSetBack` 45/8/13/17.5. The design file covers one Left-hinged door; the
plugin covers all placements, pairs and door sets.

```sh
# Regenerate at a different size and export (inset door, 4 hinges, 800x900):
solidcraft-cli run --in headless/EuroHinge.sc \
  --param EH_Count=4 --param EH_FrameW=800 --param EH_FrameH=900 \
  --param EH_OvSide=0 --param EH_OvTop=0 --param EH_OvBot=0 \
  --out door-inset.step
```

## Verification

- Default build, both routes: volume **6,676,027.2634 mm³** (analytic
  6,676,027.26), 18 faces, bbox 482 × 732 × 19 (Z −19 to 0) — confirmed by the engine and
  by the plugin's host test.
- Plugin host tests (`tests/`): defaults, a Left/Right pair (2 bodies,
  6,604,240.63 mm³), Top placement, unit-suffixed inch forms, Drilling mode,
  pocketed screws at their own depth (10 mm: 6,676,630.4492 mm³, the 3 mm
  of four Ø8 holes left in), toolpaths off, and the count-1 validator rejection — all pass on the real
  host with the exact volumes, and the toolpath cases check the names the
  run makes.
- Native tests check every placement's cup/screw positions against the
  gadget's `DrawHingeHole` maths, the pair's leaf width
  (`FrameW/2 + OvSide − Kerf/2` = 239.4125 by default), door advance
  (`DoorW + PartGap`), pocket containment (every patterned copy whole inside
  its door), dangling parameter references, that the sketch circles are
  exactly the patterned 3D cuts (every copy, every placement, single and
  pair), the routing asks for each mode, the tools the design is missing or
  mis-sized, the material that covers every door, and which earlier
  toolpaths a re-run removes (only this plugin's).

## License

Apache License 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE). `wit/plugin.wit` is SolidCraft's
plugin interface, copyright the SolidCraft maintainers, used under the same licence. It also holds the notice of the gadget this is an altered version of, unaltered.
