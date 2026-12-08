# Design: save-frame

> DESIGN ONLY, revision 1 (2026-11-20), base `6c90381d`. Q1–Q2 in `proposal.md`; the defaults follow
> the recommended options.

## Context

Read on `6c90381d`:

- **The export's video pass** — `render_raw_video_range_with(project, sources, quality, range,
  backends, cancel, progress, emit)` (`src/libs/kt-engine/src/export.rs:232`): RGBA frames on the
  project's fps grid composed by `VideoRenderer::frame_plan` on `backends.video_gpu` (the one executor,
  invariant 7); "no video device" when there is none; generators raised from `gen_sources`; source facts
  as the preview asks them; the stream memo owned by the export; an incomplete frame composed again
  before it is written (export spec). A `range = Some((a, b))` starts at `grid.align_floor(a)`.
- **Posters** — `reel_preview::render_poster` (`src/apps/kt-app/src/reel_preview.rs:784`): 320×180, own
  short-lived sources, `kt_gpu::side_engine()`, the composite cleared when incomplete; the welcome job
  first tries the preview's HELD picture (`fit_poster`); `write_poster` (`welcome.rs:423`) writes PNG
  through the `image` crate (features `png`, `jpeg`, `src/apps/kt-app/Cargo.toml:43`) by tmp + rename.
- **Entry points** — the preview's right-click menu `preview_menu_ui` (`src/apps/kt-app/src/app.rs:11898`:
  frame controls, masks, attach/detach); File → Export ▸ OTIO (`toolbar.rs:423`); commands and per-style
  key tables in `src/apps/kt-app/src/controls.rs` (`Cmd`, `OWN`, `PREMIERE`, `RESOLVE`, `FINAL_CUT`,
  `AFTER_EFFECTS`); the save seam `pick_save` (`app.rs:10609`, `KT_FILE_PICK` for tests).
- **The overwrite question** of the render (export spec, t958): the `Ask` surface, file name, size and
  date, Replace / Choose another name, nothing written before Replace.
- **Render names** — `render_file_name` (`render_dialog.rs:682`, t201): `kt-<project>-<region>-<len>s`,
  `sanitize_name_part`.
- **kt-cli** (`src/apps/kt-cli/src/main.rs`): positional `<in.kt> <a> <b>` then `--flag value`
  (`probe`, `preview`, `pause-scan`), `--size WxH`, `--force` for overwrite (t387), usage on exit 2.
- **What is shown** — `KtApp::player_project()` (the current reel as root; with `edit-versions` the
  current version), `video_playhead()` (the displayed position, invariant 12), the shown frame format
  (`frame-format-variants`, designed).

## Goals / Non-Goals

**Goals:** the frame under the playhead as a file, byte-equal to the render's frame; full size by
default; three entry points, one command; deterministic bytes; nothing at rest.

**Non-Goals:** a sequence of frames (that is a render to an image sequence, F-MED-003's other half);
copying to the clipboard; a thumbnail designer (a cover is designed in the edit itself — a title over
the moment, or an edit version made for it); WebP and TIFF in this stage.

## D1. The still is the export's frame

`kt_engine::still::render_still(project, sources, target: Quality, at: Tick, backends, cancel) ->
io::Result<Still { w, h, rgba }>` calls the export's serial video pass with `range = Some((at, at +
1))`: exactly one frame, `grid.align_floor(at)`, the same plan, keys, memo and the "compose an
incomplete frame again" rule. With no device it returns the export's error (the same words in the UI).
Not the poster path: the poster runs on the side engine and may take the preview's held picture — right
for a cover in the welcome list, wrong for a deliverable (F-EXP-011 trick 1).

## D2. Which frame

- **Project**: `player_project()` — what the preview shows: the current version, or the composition
  entered (its own raster, its own zero).
- **Tick**: the frame the preview shows: `video_playhead()` floored to the frame grid; pressed while
  playing, the frame displayed at the press (rule 2: it works during playback; the job runs beside it).
- **Raster**: the shown target's — the version's raster or the frame format chosen in the preview head
  (`frame-format-variants`), else the project's.

## D3. Size

GUI: the menu item is a submenu "Save frame as image ▸ Full size (1920×1080) · Half size (960×540) ·
1280×720" — the last only for a 16:9 target larger than it. The composite is RENDERED at that size (the
plan at that quality, as an export with `--size`), not resampled from the full frame. kt-cli: `--size
WxH` of the target's proportions (±1 px); another proportion exits 2 pointing at `--format`.

## D4. Encoding

`kt_engine::still::encode_still(&Still, Kind::{Png, Jpeg}) -> Vec<u8>` with the `image` crate (`png`,
`jpeg` features; pure Rust, pinned by `Cargo.lock`, so the bytes are the same on every machine —
invariant 11; no FFmpeg in the core, the root rule). PNG: 8-bit RGB (Q2 a; RGBA under Q2 b), the
crate's fixed compression and filter, no `tIME`/`tEXt` chunks. JPEG: quality 92, no EXIF. The type
follows the extension chosen in the save dialog (two filters, PNG first); the last type, size and folder
are remembered in `user_store` (rule 23). Written by tmp + rename (the `write_poster` rule: no half file).

WebP is not offered: the crate encodes WebP lossless only, which gives nothing over PNG; the platforms
of the channel take JPEG and PNG covers. TIFF/EXR belong to an image-sequence render, not to this.

## D5. Entry points, one command (rules 17, 22)

- The preview's right-click menu: "Save frame as image ▸" after the masks item.
- File → Export ▸ "Frame as image ▸" beside "OTIO…".
- `Cmd::SaveFrame` (group File): Ctrl+Shift+E in the Own and Premiere styles (Premiere's Export Frame
  chord), and in the other styles where the existing key-conflict guard finds it free; the key saves at
  the last size used (default full).

All three call `KtApp::save_frame(size)`. No window: the native save dialog, the `Ask` question, the
hint.

## D6. The file name

`frame_file_name(project_stem, version, format, marker, at, fps)` beside `render_file_name`:
`kt-<project>[-<version>][-<format>][-<marker>]-<HH>h<MM>m<SS>s<FF>f.<ext>` — version only when not the
main one (`edit-versions`), format only when not the master (`frame-format-variants`), marker = the named
point marker at that frame, else the innermost named range marker containing it; the same
`sanitize_name_part`. Example: `kt-demo-Short-hook-00h00m03s12f.png`.

## D7. Overwrite and failure

An existing path: the render's `Ask` question (name, size, date; Replace / Choose another name; "the
name is chosen again in Save frame…", rule 19); nothing is written before Replace. A failure (no device,
a source that cannot open, a full disk) is told in the hint in the error style (rule 16) and leaves no
file and no `.tmp`. A missing source renders its placeholder, as the render does, and the hint names it.

## D8. The job

A job on the one scheduler (`bg`, class `Visible`): opens its own sources for the still's media only
(invariant 5's offline conditions: not shared, no promised pace, finite, cancellable), uses the
export's backends (the same `ExportBackends` construction as `launch_render`), encodes, writes, closes
everything. While it runs the hint reads "Saving frame…"; when done "Saved kt-…png — 1920×1080, 1.4 MB";
a second press while one runs replaces the queued one (the newest frame wins). Closing the project
cancels it.

## D9. kt-cli `frame`

`kt-cli frame <project.kt> <time_s> <out.png|.jpg> [--size WxH] [--format NAME] [--version NAME]
[--force]`: loads with `load_project_resolved`, opens sources as `export` does (with the sidecar
index), renders, encodes by the extension, writes atomically; an existing file without `--force` exits 2
naming the flag (t387 rule); no device exits 1 with the export's words; prints `W×H bytes path`.

## D10. Class walk — "a picture of the frame taken from the preview instead of rendered"

The mechanism (F-EXP-011 trick 1): a cheap path reuses what a viewer already composited at the
viewer's size and quality. Every place the program hands a person a picture of the frame:

| Place | Source today | Verdict |
|---|---|---|
| save frame (this change) | — | export pass at target size (D1) |
| welcome poster (`welcome.rs`, `fit_poster`) | held preview picture, else side engine 320×180 | right for a cover in a list; not a deliverable — stays |
| reel strip / reel preview (`reel_preview.rs`) | offline composite at strip size | right — a strip IS small |
| effect gallery thumbnails (`fx_thumbs.rs`) | offline render of a sample | right — not the person's frame |
| scopes (change `scopes`) | the presented composite | measures what is shown — a deliberate choice of that change; named there |
| picture check (change `picture-check`) | the export pass | right |
| live-check screenshots | the window | test material only |

And "a clock in an offline output" (invariant 11): PNG `tIME`, JPEG EXIF date — none written (D4). And
"a file written without the overwrite question": render (asked, t958), save frame (D7), OTIO export
(the native save dialog's own confirmation — not verified on every platform here; listed for the
`export` capability).

## D11. Callers walk

- `render_raw_video_range_with` — unchanged; `render_still` wraps it. Callers today: kt-app render job,
  kt-cli `export`, kt-engine tests; none changes.
- `render_poster` / `write_poster` — unchanged (D10).
- `preview_menu_ui` and `PreviewMenuPick` — one new pick; the File menu (`toolbar.rs`) — one item;
  `controls.rs` — `Cmd::SaveFrame = 38`, `COMMANDS`, the five style tables, the key list test t125.
- `pick_save` — a two-filter variant (PNG, JPEG).
- `render_file_name` — a sibling `frame_file_name` sharing `sanitize_name_part`.
- kt-cli `main.rs` — one more arm; `image` becomes a dependency of kt-engine (already in the tree).

## D12. Idle

Nothing exists until the press: no device opened, no source, no thread. The job ends with its sources
closed. The menus are built only when opened. The idle live scene gains a pause after a saved frame:
no work counter.

## D13. A saved frame in the bin, classic or synced (revision 2026-11-30, the owner's G20, G21)

His answer (`kkt-26.11.30.txt` line 25) asks three things: the frame may go to the bin; besides the classic still that
never changes, an OPTIONAL synced still, synced automatically or by hand; and no clutter. So:

- **One command, one more choice in its submenu**: "Save frame as image ▸" gets "Into the bin" under the sizes (no new menu
  item elsewhere). The file is written as for a file (D6, D7) into the project's folder `<project> frames/`, and a still card
  appears in the bin, a media like any picture.
- **The card remembers where it came from**: `MediaRef.still_of: Option<StillOrigin { at, target (version, format,
  composition), size, key }>` where `key` is the moment's content key the render had (the persistent cache's frame key,
  `moment_key`). A still dropped in from a file has none.
- **Sync is a row of the card's menu**, three positions: *Off* (the classic still: never changes; the default), *Automatic*,
  *By hand*. Nothing else is added to any window.
  - *By hand*: when the moment's key differs from the card's `key`, the card wears a small "changed" mark and its menu offers
    "Update the frame" (one undo step: the file is rendered again, the card's `key` follows).
  - *Automatic*: the same render runs by itself at rest (the persistent cache's at-rest rule: after the person stops, never
    during play or a render, cancelled by a touch), and the events placed from the card show the new picture.
  - The key is asked only on a revision change of the project, by the index of moments the persistent cache already keeps:
    no frame is composed to know that the frame changed.
- **A still that contains itself** (placed inside the moment it captures) cannot sync: the card says why and stays Off.
- **Black where nothing covers the frame** (G21), in every form: the still is the render's frame.
- In the file: `still_of` by content (the next free version only when a card has it); OTIO: a picture media, the origin in
  `metadata["kt"]`.

## Applied (stage A, 2026-12-06, branch `save-frame`)

- `kt_engine::still`: `render_still` keeps the FIRST frame of the export's serial pass over `[at, at + 1)` (the frame at
  `align_floor(at)`); `encode_still` writes RGB (the alpha dropped: black where nothing covers, G21); `write_atomic` is
  the tmp + rename of the poster. The `image` crate (png, jpeg) is now a kt-engine dependency, as D11 said.
- `kt-cli frame`: `--size` within a pixel of the project's proportions, else exit 2 naming `--format`. `--format` and
  `--version` exit 2 saying this build has no frame formats or edit versions yet (`frame-format-variants`,
  `edit-versions` are not built): the project's raster is what is saved. A missing source is the render's rule of kt-cli
  (t389): a refusal naming the file, or its placeholder with `--allow-missing`.

## Applied (stage B, 2026-12-06)

- One body `KtApp::save_frame(size)` (`save_frame.rs`); the sizes' submenu `frame_sizes_menu` is shared by the preview's
  menu and File › Export; `Cmd::SaveFrame = 44`, Ctrl+Shift+E in our style and Premiere's (no other style binds it).
- What the press took — the shown project (`player_project`), the displayed frame on its grid, the size — is kept
  (`PressedFrame`) across the save dialog and the question, so another name or Replace saves that frame, not the one the
  playhead moved to since.
- The question is the render's `Ask` surface (`Ask::OverwriteFrame`), its own "where the name is chosen again" line.
- The job is a thread of its own (`BgJob::spawn`), not a `Visible` lane job as D8 said: a lane of that class pauses
  while the project plays, and D2 saves the frame pressed during a play beside the play (rule 2). It opens the project's
  sources (`open_all`, placeholders for missing files, named after the save), its own export device, and closes them.
- The last size and folder live in the workspace file (`frame_size`, `frame_dir`): the next press's and the next
  session's. The type follows the name's extension; the dialog offers both.
- The name has no version or format part yet: those come with `edit-versions` and `frame-format-variants`.

## Applied (stage C, 2026-12-06)

- `MediaRef.still_of: Option<StillOrigin { at, reel, size, key, sync }>`, `StillSync::{Off, Hand, Auto}`;
  `Command::SetStillOrigin` (the sync, and the key after an update — one undo step each); format 18 by content
  (`PROJECT_FILE_VERSION_STILLS`); the OTIO export carries `stills` in the timeline's `metadata["kt"]` ("What OTIO export
  loses"). The target is the composition the frame was taken inside (`reel`); the version and frame format parts wait
  on their changes.
- "Into the bin" ends the sizes' submenu: the frame at full size into `<project> frames/` (a free name, never another
  card's file), the card added with its origin in one step. An untitled project is refused in the error style: its
  frames folder lies beside the project file.
- The key is `Player::moment_key_at(at, size)` = `moment_key` of the build's probe plan (`still::still_key`): no frame
  composed, nothing decoded. A generator's VALUES are its source's (law P), so the bare renderer's key does not see them;
  the player's adopted sources name them. The cards' states are laid out once per (revision, build, context), and a
  card of another composition is not judged (its moment is not what the player builds).
- A card that stands inside its own moment (`still::still_in_own_moment`, over its reel's effective events) does not
  update and says why (the card's mark and hint, the menu's line).
- Automatic runs at rest only: after `AUTO_REST` (1.5 s) with no input, never during a play, a render or another
  frame's job; a touch cancels a running automatic update, the next rest runs it again; `rest_wake` asks the frame that
  starts it. An updated picture is opened anew on the media lane (`reopen_media`) and its thumbnails dropped.
- The card's sign is drawn only for a still (the states' map answers before any walk of the media, ui-frame-cost).

## Review fixes (spec-features on c3cbae8c)

- B1: the key's last size not offered for this frame (1280×720 in a vertical or square one) saves at the full size and
  says so in a warning; never a silent return.
- B2: the key's chord stands on the row of the size it saves at (`frame_sizes_menu(…, last, key)`), in both submenus;
  the hint adds "<key> saves again at the size marked with it"; a style with no binding shows none.
- B3 (checklist 35): a running save is a strip at the preview's bottom left — "saving the frame <tc>…" and ✕ — drawn
  over the picture, where no hover hint covers it (the status line puts a hover above a notice); ✕ cancels the job, the
  file is written whole or not at all, and the stop is said. t4359b holds a waiting job to test the strip and the
  cancel; the live scenario shows the strip. A second press while a save runs is refused in the error style (A2).
- A1: a still opened the export's whole device set (`export_engines`: one per core on a software adapter) for one
  frame; it opens ONE (`kt_gpu::export_engine`), kt-cli `frame` too. Live `save_frame`: eight saves 911 → 912 MB
  (689 → 1480 MB over three before).

## Review fixes, stage C (spec-features on 3ca60b6f)

- C1: an update writes a NEW file named by the moment's key (`<name>@<key>.png`, `keyed_path`) and never the old one.
  By hand, `SetMediaPath` + `SetStillOrigin` in one undo step: its undo names the old file again, which still lies there.
  Automatic: `TimelineModel::note_still_rendered` — outside undo (a fact found at rest, like a measured length), path and
  key together, the revision moved so the file remembers it; an undo of the person's edit brings back the snapshot that
  names the older file, so the card and its picture never part.
- C2: a failed update is remembered with its key (`FrameSave.failed`); the rest does not run it again for that key, the
  card wears the warning and its hint says why; a new moment or Update the frame tries again.
- C3: the new path reopens the source and the card's thumbnail through the media sync (the rewrite in place did not).
- C4: inside its own moment a card does not follow: its sync is kept, By hand and Automatic are offered disabled with the
  reason under them (the spec said "turns Off", which would switch a person's choice off by itself — rule 20).
- A1 the changed sign wears a dot; A2 a card of another composition says so in its hint; A3 the first frame after an
  opening is no rest; A5 is found-defects 848's (branch `bin-card-names`).

## What's new (planned line)

"Save the frame under the playhead as a PNG or JPEG picture — at the full size of the video or a
thumbnail size — from the preview's right-click menu, File → Export, or Ctrl+Shift+E. It is the very
frame the render writes, not a screenshot of the preview."

## Rejected

- **Taking the preview's picture** — its size and quality follow the preview (VEGAS, Shotcut).
- **The poster path at full size** — the side engine, not the export's executor; a held picture shortcut.
- **FFmpeg's PNG/MJPEG encoders** — their bytes may differ across FFmpeg 6–9 builds; the `image` crate's
  are pinned by the lock file.
- **A frame dialog window** — rule 22; the size is a submenu, the type is the save dialog's filter.
- **WebP/TIFF now** — D4.
