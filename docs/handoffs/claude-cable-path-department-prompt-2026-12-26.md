# Handoff: Cable Path department pop-up (slice 1)

Owner: Claude (thread "Redesign Cable Path by department"). Date: 2026-12-26.

## Scope
Finishing a new cable path now opens a pop-up: one coloured button per department
(number keys 1 to 9), plus "Other…" with a free-text name and colour. Escape goes
back to the trace. Existing departments, colours, grouping and bulk assign
(ADR-0012, migration 26) are unchanged. No migration.

## Files changed
- `crates/project-store/src/cable_departments.rs`, `lib.rs`: `ensure_cable_department`.
- `crates/app-core/src/workspace.rs`: `trace_in_named_department` (validates, reuses an existing key, else creates).
- `apps/desktop-tauri/src-tauri/src/lib.rs`: command `ws_trace_named_department`.
- `apps/desktop-ui`: `DepartmentPrompt` (department_ui.rs), `app.rs` wiring, `api.rs`, `workspace_state.rs` (`dept_prompt`), style, English texts.
- Tests: `crates/app-core/tests/departments.rs` (new test), `apps/desktop-ui/tests/department_prompt.rs`.

## Checks
- app-core and project-store tests: VERIFIED pass (Linux).
- desktop-ui SSR tests department_prompt and i18n: VERIFIED pass. wasm32 `cargo check`: VERIFIED.
- Tauri crate compile: NOT RUN (gdk-3.0 missing in the cloud container). The new command is a 5-line wrapper.
- Real window click-through, Windows, macOS: NOT RUN.

## Known issues / decisions
- The seeded "Audio" department is shown as Audio, not "Sound"; rename is a one-line seed change if wanted.
- Cabling list per department and category: owned by the needs thread (ADR-0015, `ws_cable_needs`); the page that shows it is next here.

## Next step
Slice 2: easy regroup view (move cables between departments in one click); slice 3: cabling-list page on `ws_cable_needs`.

## Storage & Cleanup Report
- Disk before: 9.1G used, 60G avail (cloud). After: NOT RUN (measured at PR time only).
- Build artifacts removed: none. Cleanup intentionally skipped: `target/` kept for rebuild time.
- Remaining oversized directories: UNVERIFIED. Recommended: none.

## Slice 2: regroup list (PR on branch claude/cable-path-regroup-1)
Plan pane, Departments section: "Unassigned / All" switch, one row per traced cable with one coloured square per department (one click assigns, one save, all or nothing through the existing bulk assign), and an "All of these →" row of squares for the whole shown list. UI only, no migration, no new command.
Checks: desktop-ui tests (all pass) incl. `department_prompt.rs`, wasm32 check pass. NOT RUN: real window.
Slice 3 (cabling list page) waits for the needs thread's `ws_cable_needs` (not on main yet).

## Slice 3: "Besoins en câbles" tab (branch claude/cable-needs-page, stacked on PR 343)
New bottom tab next to Statistiques: department > category > cable type with stock pieces, measured and provisional lengths in separate columns, findings ("À vérifier") through `tr_msg`, Actualiser, and CSV export (summary / cables). Calls `ws_cable_needs` once when the tab opens and on Actualiser, never per edit. The UI adds up nothing. Files: `apps/desktop-ui/src/needs_ui.rs`, `schedule_tabs.rs`, `takeoff.rs`, `app.rs` (NeedsCtl context), style, English texts, test in `tests/department_prompt.rs`.
Checks: desktop-ui tests pass (49 test binaries ok), wasm32 check pass. NOT RUN: real window, Tauri crate, Windows; the page has only been rendered with synthetic data in SSR.
Branch also contains PR 342's commit (regroup list) until that merges.

## Slice 4: ceiling height (branch claude/ceiling-height, ADR-0017)
Mubeen's choice (card, 2026-12-26): one project height, added twice per cable as its own line. Migration 45 (`ceiling_height`, append-only `ceiling_height_history`); `SlackSettings` carries the rule into every calculation (`RISE-CEILING`, `VerticalTransition`, approval like slack: unapproved = warning, nothing added); same-path cables in the needs list rise too, pull-sheet lengths do not. UI: "Hauteur sous plafond" card in the Plan pane. Command `ws_set_ceiling`.
Checks: workspace tests pass on Linux (new `crates/app-core/tests/ceiling.rs`: unapproved adds nothing, approved adds exactly 2 x h as a "plafond" line, persists, removal restores, bad heights refused); desktop-ui tests pass; wasm32 check pass. Upgrade tests that drop later tables were updated for migration 45. `ledwall_ui` editor test now renders on a 32 MB thread (it overflowed the default test stack once this change landed; unrelated code).
NOT RUN: Tauri crate compile, real window, Windows. Not built: per-department height, per-cable rise.

## Slice 5: Tracks tab "Par département"
Tracks tab (Pistes) gets a Par type / Par département switch (type is the default). By department: one block per department in the project's order with its colour, cables without one under "Sans département"; a department with no cable is left out. Display only (`department_groups`, tested). Branch claude/tracks-by-department, stacked on claude/ceiling-height (PR 349). NOT RUN: real window.
