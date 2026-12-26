# Handoff: Media Server page as one QLab-style cue workspace, slice M1

Owner: Claude thread "Rebuild Media Server page as QLab-style cue UI". Date: 2026-12-23. Status labels as in CLAUDE.md.
Skills used: none invoked as tools; verification by cargo and a Chromium run.

## Scope
The Media Server page no longer opens straight onto the player. It is a cue workspace in the style of QLab and I MISS CUE:
desk (GO, pause, stop, time, next cue, macros, panic), an add/move/delete bar, the cue list, and an inspector for the selected cue.
The list is the project's own cue list (`showctl`), run by the same `ShowRunner` as the Cues page. A second pane, "Lecteur",
holds the full player (outputs, carts, effects, tools) until each of those has its own panel here.

## Files changed
- `apps/desktop-ui/src/media_server_ui.rs` (rewritten): panes, list, selection (kept across page rebuilds), inspector tabs.
- `apps/desktop-ui/cue-workspace.css` (new, `qw-` classes, tokens only) and its link in `index.html`.
- `apps/desktop-ui/src/media_cue_ui.rs`: `Field::File` (a new media cue starts without a file).
- `apps/desktop-ui/src/cue_ui.rs`, `live_ui.rs`: `kind_label`, `space_is_go` made `pub(crate)`. `shell.rs`: page gets the project.
- `apps/desktop-ui/src/i18n_en.rs`: English texts.

## Behaviour
- Add Audio, Video, Image, Note, Wait, Go to, Section under the selected cue (QLab style). Arrow keys move the selection, Enter sets standby, Space is GO.
- Inspector tabs by kind: Basics (number, name, pre-wait, duration, post-wait, continue, armed), Media (file, start, end, loops),
  Levels and fades (volume, fade in, fade out), Output (output, layer, opacity), Settings (light channels and fade, OSC address, go-to target).
- A refused value is shown and nothing is saved.

## Checks
- `cargo test -p cablepath-desktop-ui --lib media_server`: 7 pass (VERIFIED).
- Chromium run against the real core (`webhost` example, wasm built `--no-default-features --features tauri`): added six cue kinds, edited
  every tab, GO started cue 1 and moved standby to cue 2, no console errors (VERIFIED, synthetic data, screenshots in the thread).
- Full desktop-ui test list and clippy: see the PR description.
- NOT RUN: Windows, Tauri window, the Lecteur pane (the slot script needs the Tauri shell), real media playback of a cue from this list.

## Known issues and limits
- No player preview or output panel inside the Cues pane yet; outputs, carts, effects, MIDI, VST3, tools stay reachable only in Lecteur.
- No drag to reorder (buttons only), no colour flags, no per-cue hotkey or triggers, no groups or fades as cue kinds (matrix slices U2, U3).
- File is typed, not picked. Media duration is not read from the file.

## Next step
M2: preview and output panel beside the list (player output windows, blackout), then group, fade, start/stop cues from the matrix U2,
then carts and triggers. Windows run on the PC when it is free.

## Storage & Cleanup Report
- Disk before/after: NOT RUN (cloud). `target/` holds wasm and test builds; delete `target/debug/deps` executables over 20 MB if the disk fills.
- Removed: nothing. Skipped: cargo clean. Recommended: none.

---
# Slice M2 (same day): link, fit, control cues

- Audio-to-video link: Media tab of a video cue, "Piste audio liée". Moves the audio cue under the video and sets the video to continue with no wait, so one GO starts both (`media_server_ui::link_audio`, tested).
- Fit selector (Output tab): Auto (whole picture), Fill, Stretch, Native size. New `MediaCue.fit`, sent to the player as `fit`. This is picture fit per cue. A per-OUTPUT resolution (window size, display mode) is not built: it lives in the player's output settings and the Tauri output placement.
- Control cues: Start, Stop (with fade), Pause, Resume, aimed at a media cue by number. `showctl::control`, `CueKind::Control`, migration 40 (kind `control`), `host/cue-link.js` now handles stop fade, pause, resume. Problems are shown in the list (empty target, unknown number).
- Fixed an old failing test: `crates/project-store/tests/cuelist.rs` media round trip used an empty `cont`.
- Checks: showctl, app-dto, project-store, desktop-ui lib/i18n/render, app-core `control_cues`: pass. Chromium run against the real core: pass, screenshots in the thread.
- NOT RUN: Windows, real playback of linked or control cues (the player side of pause/resume/stop-fade is only reached from the Tauri window), the Lecteur pane.

## Slice M3a: every player option in the inspector (2026-12-24)

Owner: Claude. Scope: the inspector carries all per-cue player properties, not a subset.

- `crates/showctl/src/media_props.rs`: one table of 60 properties (group, range, default, which media), mirroring the player's `model.js`. `MediaCue.props` holds only values that differ from the default; `player_cue` passes valid, applicable ones to the player under the player's own names; `problem()` flags unknown, out-of-range or non-applicable ones.
- `apps/desktop-ui/src/media_props_ui.rs` + `media_server_ui.rs`: tabs are Base, Media (time, rate, end action, crossfade, fade to black), Levels and fades (+ pan, mute, solo, trim, routing, polarity, device), Audio effects (denoise, filters, EQ, compressor, de-esser), Output (+ position, rotation, scale, blend, crop, soft edge, flip), Video effects (colour, blur, greyscale, sepia, invert). Each group has a reset button.
- Not added on purpose: hotkey, wall-clock, timecode and MIDI triggers (the project cue engine does not run them, controls would do nothing); notes and colour flags (cue record has no field); channel matrix, VST3, gain automation, slices (the player UI keeps these).
- Checks: showctl 103, desktop-ui lib 47, i18n 7, render 105: pass. Browser run against the real core: every tab on a video and an audio cue, values persist. NOT RUN: Windows window, real playback of the new properties.
- Known: two edits sent within a few milliseconds can lose the first (each edit reads the list before the previous save returns); a person typing does not hit it.

## Storage & Cleanup Report

Disk space before/after: NOT RUN (cloud session, not measured). Build artifacts removed: none. Remaining oversized directories: `target/` (debug wasm and test builds, not measured). Skipped: no cleanup of `target/`, policy forbids deleting it wholesale. Recommended: delete `target/debug` on the PC only if it nears 5 GB.

## Slice M4: output resolution (2026-12-24)

Per output (Settings > Outputs > Resolution): Auto (default, unchanged), 720p, 1080p, 4K. A fixed size lays every cue out on a canvas of that size inside the output window (`#scaler` in `crates/showplayer/web/outputs.js`), scaled to fit with black bars. Stored as `res` on the output definition; empty means Auto. The engine file was edited because the output window lives there.

- Checks: showplayer crate tests 66 pass; `scripts/e2e/player-browser.js` passes with a new check (1080p canvas scaled and centred in the window, Auto restores a full-window picture) in Chromium. NOT RUN: Windows window, a real second display, 4K playback load.
- Known: the corner-pin editing handles are drawn in window coordinates, so with a fixed resolution of a different aspect ratio than the window they sit off the picture edge; the pin itself is applied to the canvas.

## Storage & Cleanup Report (M4)

Disk before/after: NOT RUN (cloud session). Build artifacts removed: none. Skipped: `target/` kept (policy). Recommended: none.

## Slice M6: notes and colour flags (2026-12-24)

Every cue now has a free-text note and a colour flag (red, orange, yellow, green, blue, purple). Migration 41 adds `notes` and `color` to `cues` (ALTER, no table rebuild; `color` is CHECK-limited). `CueRecord`/`CueDto` carry them (serde default, older saved lists load). The Basics tab has Colour and Notes; the list shows the colour as a bar on the cue number.
Checks: project-store cuelist round trip (and an unknown colour is refused), persistence edge cases, desktop-ui lib 48, i18n 7, render 105 pass; browser run against the real core: note and colour persist and the flag shows. NOT RUN: Windows window; the cue sheet export does not print notes yet.

## Storage & Cleanup Report (M6)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.
## Slice M5: fixes from the Windows run (2026-12-24)

PC run of main 18a254f (throwaway build, own identifier, meter readings instead of listening): GO picture and sound, pan, mute, high-pass, rate, hue, rotation, fit and Panique VERIFIED; Pause/Resume of the picture VERIFIED; Stop, Settings > Outputs > Resolution, other fit options and EQ NOT RUN.

Fixed here:
- Pause, Resume, Stop and Start on a video now also act on the audio linked to it (`control_messages`).
- The "Arrêter" button stopped the show but not the player; it now stops the media too.
- A cue inserted after a linked video goes below its audio, so the link is not cut.
- Number fields show their allowed range (a high-pass of 8000 Hz was refused with the error line only; the player's range is 20 to 2000).
- A media cue whose file does not exist is flagged "fichier média introuvable" (app-core, like QLab's missing file).

Not changed: a linked audio keeps its own rate when the video rate changes (by design for now).
Checks: desktop-ui lib 50, i18n 7, render 105, app-core media_files and control_cues pass. NOT RUN: Windows retest.

## Storage & Cleanup Report (M5)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: remove the PC throwaway worktree `StageBay-pcrun` and `StageBay-pcrun-shots` once reviewed.

## Slice M7: audio slices (2026-12-24)

An audio cue can play parts of its file in order (the player's own slices: start, end, repeats; end empty = to the end of the file, repeats 0 = endless, last slice only). `MediaCue.slices` (showctl `Slice`, `slices_problem()`), sent to the player as `props.slices`; the Media tab of an audio cue has the slice list (add, edit, delete). A wrong slice (end before start, endless in the middle, over 999) is refused with a message and changes nothing.
Checks: showctl media tests (8), desktop-ui lib 51, i18n 7, render 105 pass; browser run against the real core. NOT RUN: Windows, real playback of slices (the player's own slice code is unchanged).

## Storage & Cleanup Report (M7)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## Slice M8: Triggers tab, hotkey and wall clock (2026-12-24)

Every cue has a Triggers tab. A trigger starts the cue by itself, ignoring its pre-wait and leaving NEXT where it is (like an emergency macro), while the project is open in StageBay and the cue is armed.
- **Hotkey**: press the key in the field, add it. Stored as the keyboard registry's canonical text. The registry stays the one place for keys: the single existing key handler in `shell.rs` asks the show runner only for a chord the registry does not know, never while typing a plain key and never while the palette is open. A chord the registry owns (Ctrl+K) or reserves (Ctrl+C) is refused with the reason.
- **Wall clock**: `HH:MM` or `HH:MM:SS`. The runner compares the time of day between two 100 ms ticks (`trigger::clock_due`), also across midnight; a clock set back never fires twice.
- Storage: migration 42, column `cues.triggers` (JSON, empty for none, `json_valid` check). `showctl::trigger` holds the data and the time arithmetic; `Engine::trigger_cue`; `ShowRunner::hotkey`; unreadable trigger text is reported on the Cues page problem list and skipped at run time.
- MIDI and timecode triggers are not built (not accepted by the parser): next, in the PC sitting.

Checks: showctl lib 108, project-store cuelist 9 and persistence_edge_cases 28 (1 ignored), app-core show_control 6, desktop-ui lib 53, i18n 7, render 105 pass. Browser run against the real core: F7 started cue 1, a clock trigger 6 s ahead started cue 2, Ctrl+K refused, 99:99 refused (VERIFIED in Chromium, screenshots `media-server-ui/triggers/`). NOT RUN: Windows window (the key handler is the registry's own listener, but a real run is still owed), a trigger firing a media cue with real playback, a clock trigger across real midnight, keyboards with AltGr.

## Storage & Cleanup Report (M8)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## Slice M9: smooth/sharp scaling (2026-12-24)

New player property `scaling` (`smooth` default, `sharp`), in the Output tab for video and image cues: "Mise à l'échelle" / Scaling, choices Lissée / Nette (pixels visibles). It is `image-rendering: pixelated` on the cue's picture, so enlarged pixels stay square (pixel art, LED test patterns). Catalogue entry in `showctl::media_props`, default in `model.js` DISPLAY, applied in `engine.js` `applyDisplay` (the one player-engine edit, next to the fit line). Only the non-default value is stored on the cue.

Checks: showctl 109, showplayer 68, desktop-ui lib 53 and i18n 7 pass; `scripts/e2e/player-browser.js` PASS with a new assertion (a running picture goes `pixelated` for sharp and back to the default for smooth). NOT RUN: Windows window; a real enlarged picture on a projector.

## Storage & Cleanup Report (M9)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## Slice M10: anchor point (2026-12-25)

New player properties `anchorX` and `anchorY` (percent from the picture's centre, -100 to 100, default 0) in the Output tab of video and image cues: the point the picture rotates and scales around (QLab's anchor). In the player it is the layer's `transform-origin` (`50 + x/2 %`, `50 - y/2 %`, so a positive Y is toward the top like Position Y), set in `applyDisplay`. Catalogue entries in `showctl::media_props`, defaults in `model.js`. Position, rotation and scale keep their meaning; only the pivot moves.

Checks: showctl 109, showplayer 68, desktop-ui lib 53 and i18n 7 pass; `scripts/e2e/player-browser.js` PASS with a new assertion (anchor 100/100 gives origin `100% 0%`, back to `50% 50%`). NOT RUN: Windows window; a real rotation around a corner.

## Storage & Cleanup Report (M10)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## Slice M11: rotation X and Y (2026-12-25)

New player properties `rotationX` (tilt over the horizontal axis) and `rotationY` (turn over the vertical axis), -180 to 180, default 0, in the Output tab of video and image cues, next to the existing Rotation (Z). The player adds `perspective(1200px) rotateX() rotateY()` to the layer transform only when one is set, so a flat picture keeps exactly its old transform. The pivot is the anchor point (M10). Catalogue entries in `showctl::media_props`, defaults in `model.js`, `applyDisplay` in `engine.js`.

Checks: showctl, showplayer, desktop-ui lib, i18n pass; `scripts/e2e/player-browser.js` assertion that X/Y reach the transform and that a flat picture has no 3D transform. NOT RUN: Windows window; how the perspective strength (fixed at 1200 px) compares with QLab's; crop and feather of a tilted picture on a real output.

## Storage & Cleanup Report (M11)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## Slice M12: live edits of a running cue (2026-12-26)

Found in the Windows retest of 2026-12-25: an edit of a media cue that is playing (mute, output, picture settings) only applied at the next GO. Now `ShowRunner::load` compares the new list with the old one; every media cue that is running and whose settings changed is sent to the player as `{ op: 'update', id, cue }` (`cue_ui::live_edits`, `media_update_message`). `cue-link.js` lays the fresh settings (all defaults included, so a value that returns to its default is reset too) over the replica cue and calls the player's own `liveUpdate`. The file of a playing cue is not swapped live; that waits for the next GO. Cues that are not playing are left alone.

Checks: desktop-ui lib 54, i18n 7, render 105, showplayer 69 pass; `scripts/e2e/player-cue-link.js` passes with a new check (level and pan change on a playing cue, pan returns to default, the cue keeps playing, an unknown cue is ignored). NOT RUN: Windows window (cue-link.js and the page change only; media-server-slot.js is not touched); mute during real playback is the case to retest.

## Storage & Cleanup Report (M12)

Disk before/after: NOT RUN (cloud). Build artifacts removed: none. Skipped: `target/` kept. Recommended: none.

## M13: a media cue starts the player by itself

- Owner: Claude. Date: 2026-12-26.
- Why: on the Windows retest, GO on an audio cue answered "the media player is not running: open the Media Server page once", and after Stop or Panic the player had to be started again by a video cue.
- Change: `apps/desktop-ui/media-server-slot.js` only. `window.stagebayMedia` now creates the player (operator page and playback page) behind the page that shows when a **start** arrives and no player exists, keeps the cue in a queue, and sends the queue 600 ms after the two pages have linked up. A stop, pause, resume or edit with no player is a quiet no-op. A panic drops cues still waiting. It still answers `false` when there is no desktop shell.
- Check run: `node scripts/e2e/media-slot-autostart.js` (the real slot script against stand-ins for the page): 4 cases, VERIFIED.
- NOT RUN: a real StageBay window on Windows. Repo rule: slot-script changes are run in a real window before they are merged. The 600 ms wait before the first cue is a guess; the check is that GO on an audio cue right after the app starts plays, and a second GO after a Panic also plays.
- Not changed: the French/English message for "player not running" (now only seen without a desktop shell).

## Storage & Cleanup Report

- Disk space before / after session: NOT RUN (cloud session, no build; only a Node script ran).
- Storage recovered: none. Build artifacts removed: none.
- Remaining oversized directories: UNVERIFIED (nothing measured).
- Cleanup skipped: all, nothing generated.
- Recommended: none.

## M14: Windows retest of M3a to M12 (2026-12-26)

Throwaway build of origin/main 51b309a (includes PR 321, not PR 334 or 340), own Tauri identifier, driven through Remote Control on the Windows PC. No code changed, nothing committed or deleted there. Screenshots stayed on the PC.

- VERIFIED: GO of video with linked audio; Pause, Resume, Stop cues; workspace Stop button (one first click did nothing once, not reproduced); fit Auto/Fill/Stretch/Native; rotation, rotation X/Y, anchor with rotation, position and scale; resolution Auto/720p/1080p/4K (4K webview about 807 MB); high-pass 1500 Hz works and above 2000 Hz shows the range line; pan -1 (left 0.298, right 0.000); mute (peak 0.000 over 45 s); input trim -24 dB; EQ low +12 dB (clips at 1.000, there is no limiter); notes and colour flag (survive a restart); wall-clock trigger (cue 1 at 11:54:00 started, cue 2 followed); Ctrl+K refused in the Triggers tab; missing file line.
- FAILED: F7 key trigger on cue 6. Pressed 3 times, cue did not start. Cause UNKNOWN. Not proven: WebView2 taking F7 (caret browsing) before the page, or the way keys were sent. The shell handler works in Chromium. A retry with F8 and a plain letter is the next check.
- PARTIALLY VERIFIED: audio slices (rows take times and loops, playback not confirmed); sharp vs smooth (selects, no visible difference unless enlarged).
- NOT RUN: EQ mid and high; mute during playback with PR 334; the player auto-start of PR 340.
- Findings: output and audio edits applied only at the next GO (fixed in PR 334, recheck pending); GO on an audio cue failed until a video cue had started the player (PR 340).

## Storage & Cleanup Report

- Disk space before / after: UNVERIFIED on the PC (free virtual memory 9.3 to 10.3 GB measured, not disk). Cloud side: NOT RUN.
- Storage recovered: none. Build artifacts removed: none.
- Remaining oversized directories: UNVERIFIED. Throwaway PC folders `StageBay-pcrun` and `StageBay-pcrun-shots` stay until Mubeen says "clean up"; `StageBay-player-test*` untouched.
- Recommended: close the throwaway test app (still running on the PC).

## M15: Go to and Back also stop the media player

- Found on the Windows retest: "Go to" on the playhead cleared "Now" while picture and sound kept playing. The engine stops everything running when it jumps or steps back, but the media player was not told.
- Change: `ShowRunner::go_to` and `ShowRunner::back` (`apps/desktop-ui/src/show_run.rs`) send the media player a stop-all before the engine acts, the same as Panic.
- Checks: `cargo check -p cablepath-desktop-ui --target wasm32-unknown-unknown --no-default-features --features tauri` compiles (VERIFIED). NOT RUN: a browser or Windows run of Go to with a media cue playing (the stop call exists only in the wasm build with the desktop shell).

## Storage & Cleanup Report

- Disk space before / after: NOT RUN (cloud session, check build only). Storage recovered: none. Build artifacts removed: none.
- Remaining oversized directories: UNVERIFIED. Cleanup skipped: all. Recommended: none.
