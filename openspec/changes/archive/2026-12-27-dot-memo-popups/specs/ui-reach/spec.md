## MODIFIED Requirements

### Requirement: One hint; an impossible action is an error; there are no layers over the interface
The hint's place SHALL be one — the bottom right of the status line, priority hover → mode
→ message → standby line; there MUST NOT be pop-up tooltips or teaching overlays (`tooltip_delay` is blocking): a bare tooltip call shows nothing, so the interface's sources SHALL hold none of it (t4613 counts them: zero) — what a hint has to say is said in the status line. A refused gesture SHALL be shown in an error style,
overriding the hover: the obstacle is highlighted, and if it is outside the view the
side and the distance are named, and at the edge of the strip a red arrow. A grey hover means "here is what can be done", not
"it cannot be done".
Why: the owner's decision "there are no pop-up hints at all" and the complaint "the hint is a pale faded little thing — everywhere such situations are made as errors"; both are direct requests and do not
change without a new one.

#### Scenario: A blocked move is an error with the address of the obstacle
- **WHEN** the move of an event runs into a neighbour, including one outside the view
- **THEN** the obstacle is known (there is something to highlight), in the status line the kind "error" overrides the hover, and outside the view — where to look
- **TEST** t172 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: There are no tooltips
- **WHEN** two frames pass after hovering
- **THEN** no egui layer has the `Tooltip` order
- **PATH** hover any control → two frames pass → no layer of the `Tooltip` order exists; the cause is read apart: the applied style's `tooltip_delay` is an hour or more
- **TEST** t83 (`src/apps/kt-app/src/layout_tests.rs`) holds the symptom; t5100 (`src/apps/kt-app/src/reach_tests.rs`) holds the cause

#### Scenario: A hint's words are made on the frame that shows it
- **WHEN** the effects graph is drawn frame after frame with the pointer away from it, and then the pointer comes over an input socket or over an extra output's dot
- **THEN** no frame makes a text that nobody reads: a hint with words of its own (`tf!`, `format!`, a name a function returns as a `String`) goes through `app::hint_when`, which makes it where the status line shows it, and the words under the pointer are the catalog's own — a socket names itself, an output's dot names the output (t4613 reads every `hint_into` call of the interface's sources and hovers a socket; it was red on the old code at four sites)
- **PATH** open an event's effects with a Vignette between two Geometry nodes → hover the last Geometry's input socket → the status line says "In: drag the wire away to move it or take it off" → move the pointer off the graph → the status line goes back to its standby line
- **TEST** t4613 (`src/apps/kt-app/src/reach_tests.rs`), t4609 (`src/apps/kt-app/src/node_editor_tests.rs`)

#### Scenario: A hint that stood as a pop-up reaches the status line
- **WHEN** the pointer is over a factory preset's button in the effect picker's Presets, and then over **Delete** in the context menu of a preset of the person's own
- **THEN** in the same frame the status line shows, with the kind "hover", why the factory preset has no menu ("A factory preset: it is not renamed or deleted" — its words changed in the five catalogs to say it) and then what Delete does ("Deletes the preset file entry: undo does not bring it back" — the catalog's own words, changed in no language); each line fits the status strip; no egui layer has the `Tooltip` order, and the applied style's `tooltip_delay` is an hour or more
- **PATH** open an event's effects → the picker → Presets: hover a factory preset → the status line says "A factory preset: it is not renamed or deleted" → right-click a preset of your own → hover Delete → the status line says "Deletes the preset file entry: undo does not bring it back"
- **TEST** t5100 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A name too long for its place is read in the status line
- **WHEN** an effect chip's name, a chain head's label or the morpher's source name is cut with an ellipsis — whatever its count of letters: "Chromatic aberration", nineteen, is cut on every chip — or a preset's name is cut — on its button, in the caption under its picture in the Presets row, or on a single-effect preset's cell under its effect's card — and the pointer is over it
- **THEN** the status line shows the whole name — for a chip and a head the control's own hint follows it on the same line ("<name>: <hint>"), and where the two do not fit the status strip's width, the name alone; with the pointer away nothing is made; the label itself is as before, cut with an ellipsis, and the layout does not move
- **PATH** open an event's effects with a Chromatic Aberration → hover its chip → the status line says "Chromatic aberration", then what a slot does → hover the chain's head with a cut label → its whole name, then the head's hint → the morpher's window: a source with a long file name → hover the name → the status line says it whole → the picker: a preset with a long name → hover its button, the caption under its picture, or its cell under its effect's card → the whole name
- **TEST** t5101 (`src/apps/kt-app/src/node_editor_tests.rs`: a chip and a head), t5102 (`src/apps/kt-app/src/reach_tests.rs`: the morpher's source and a preset's name in its three forms)

#### Scenario: No bare pop-up remains in the interface's sources
- **WHEN** t4613's reader walks the interface's sources
- **THEN** it counts the calls of `on_hover_text` and holds the number at zero; one that comes back, by any caller, is red with its file and line
- **PATH** there is no gesture: a developer adds a bare `on_hover_text` → t4613 is red and names the file and the line
- **TEST** t4613 (`src/apps/kt-app/src/reach_tests.rs`)

### Requirement: The FFmpeg window tells what the download does, how fast, and where it went
Before the click on **Download FFmpeg <pin>**, the FFmpeg window SHALL say what will happen: the
archive's name and size; the source and its mirror; the check against the SHA-256 built
into Kinetren (shortened in the sentence; the whole value stands under it in monospace — a text a person can
select in a left-to-right language — beside a **Copy** button that puts it on the clipboard); that only the DLLs and the licence
are unpacked, and into which folder; that nothing else on the computer changes; and that
deleting the folder removes it. During the download the window SHALL show the host in use with
"mirror k of n", the received and total size, the speed and the time left (a rate smoothed
over the last seconds; a dash while nothing arrives), the verifying step, and "unpacking: n
of m files". After a success the window SHALL name the installed folder and the verified hash,
the whole of it in the same form. After a
failure it lists one line per mirror tried, with that mirror's reason. When the folder of the pin's name appears in the download folder while the download runs, the window SHALL keep that
folder, show nothing as installed, and say in the error style which folder appeared, that it is the one kept and used and
this download is not, and what to do: **Rescan**, or a restart if FFmpeg is already loaded; the Download button is gone, as after any download, and nothing is rescanned until
the person asks. An **Open folder** button
SHALL open the installed folder, or the folder of the loaded FFmpeg, in the system file
manager. The texts come from the five catalogs. The window repaints only while the
download runs (invariant 12), and the speed and time left are computed by a pure function of the
samples.
Why: `kkt.txt` 2026-10-27: "the FFmpeg download window is not informative — what speed,
where it installs, etc." The person clicked Download and saw only "Connecting…" and
"X of Y MB". The source, the mirror, the folder and the reason of a failure stayed inside
the program.

#### Scenario: Speed and time left are honest numbers
- **WHEN** the rate function is fed byte samples: steady 4 MB/s for 5 s; a burst then a 3 s stall; no announced total (the pinned size is used); the first sample only
- **THEN** steady gives 4.0 MB/s and the time left from the remaining bytes; the stall gives a dash for the speed and no time left (not an infinite or frozen value); without a total the pinned size is the total; one sample gives a dash; the function allocates nothing per frame
- **PATH** View → FFmpeg… → **Download FFmpeg 9.0.2** → the bar reads "12 of 57 MB · 4.0 MB/s · about 11 s left" → the network stalls → the speed shows "—" and the time left disappears instead of growing → bytes arrive again → speed and time left come back
- **TEST** t948 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

#### Scenario: Before the click the window says what will happen
- **WHEN** the harness opens View → FFmpeg… with the Windows rules forced and no pin folder, the download root pointed into the test's own folder
- **THEN** the window shows the archive name `ffmpeg-9.0.2-full_build-shared.7z`, its size in MB, the hosts `www.gyan.dev` and `github.com` (as the mirror), the first 16 hex digits of the pinned SHA-256 (the whole value in the monospace text under the sentence, beside **Copy**), the folder `<root>/9.0.2`, and the line about removal; the **Download** and **Open folder** buttons are there; nothing repaints while the window rests
- **PATH** View → FFmpeg… → the window shows the current state, then the block "Download gets ffmpeg-9.0.2-full_build-shared.7z (57 MB) from www.gyan.dev (mirror: github.com), checks SHA-256 4d2060a8b34a940a…, unpacks only the DLLs and the licence into …\kinetren\ffmpeg\9.0.2; nothing else changes; delete the folder to remove it" → under the sentence the whole hash stands in monospace, **Copy** beside it → the buttons **Download FFmpeg 9.0.2**, **Open folder**, **Locate folder…**, **Rescan** are in the row below
- **TEST** t950 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: During the download the window shows source, speed and time left
- **WHEN** the harness starts the download from a local test server pair (the first mirror answers 404, the second serves the t848 archive slowly)
- **THEN** while bytes arrive the window shows "127.0.0.1 — mirror 2 of 2", "X of Y MB · S MB/s · about T left", and under "Tried:" the first mirror with "404"; then "Checking SHA-256…" and "Unpacking: n of m files"; the bar and the text move; **Cancel** is shown instead of **Download**
- **PATH** View → FFmpeg… → **Download FFmpeg 9.0.2** → the bar appears with "127.0.0.1 — mirror 1 of 2, connecting…" → a line "Tried: 127.0.0.1 … — 404" appears and the bar shows "mirror 2 of 2" → "1 of 3 MB · 0.5 MB/s · about 4 s left" grows → "Checking SHA-256…" → "Unpacking: 2 of 3 files" → the bar is gone
- **TEST** t951 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: After the download the window says where it went, or why it did not
- **WHEN** the harness download from the test server succeeds; then a second harness run where both mirrors fail (404, then a hash mismatch); in both runs **Open folder** is pressed
- **THEN** after the success the window shows "Installed into <root>/9.0.2", "SHA-256 … matches", and the whole hash under it in the same form as before the download, and (with FFmpeg already loaded) the existing "restart to use it" line of ffmpeg-9; **Open folder** asks the file-manager seam to open `<root>/9.0.2`; after the failure the window lists both mirrors, each with its own reason (404; "checksum mismatch: expected …, got …"), the folder has no traces, and **Open folder** opens the download root
- **PATH** (continuing the previous path) the bar is gone → the window shows "Installed into …\kinetren\ffmpeg\9.0.2" and "SHA-256 4d2060a8… matches", the whole hash beside **Copy** under it → **Open folder** → Explorer opens the folder with the DLLs and the licence → (another run, no network) **Download** → after a while red "FFmpeg was not installed:" with two lines "www.gyan.dev — …" and "github.com — …" → **Open folder** → the download folder, without leftovers
- **TEST** t952 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The new texts are in every catalog and every font
- **WHEN** the catalog and font guards run over the new `[ffmpeg]` keys and the changed `[msg]` one
- **THEN** all five catalogs have every key with the same positional placeholders, no extra or unused keys, every non-ASCII glyph is in the loaded fonts, and t100, t125, t128 and t171 stay green
- **PATH** View → Language → Arabic (then Chinese, Russian, Spanish) → View → FFmpeg… → the "what happens" block with the whole hash and **Copy**, the progress line and **Open folder** are in that language with no tofu boxes and no English left over → the effect picker: hover a factory preset → the status line says in that language why it has no menu
- **TEST** t953 (`src/apps/kt-app/src/i18n_tests.rs`, `src/apps/kt-app/src/font_tests.rs`)

#### Scenario: A folder that appeared meanwhile is kept, and the window says so
- **WHEN** the harness window (the Windows rules forced, its download root in the test's own folder) starts the download from a local test server that serves slowly; while it runs the folder `<root>/9.0.2/` is made with a file of its own; the download ends; **Open folder** is pressed
- **THEN** the folder is still there with its file and the download root holds no temporary folder; the window shows "FFmpeg 9.0.2 appeared in the download folder meanwhile. That folder is kept and is used; this download is not. Press Rescan, or restart if FFmpeg is loaded." in the error style, no "Installed into" and no "SHA-256 … matches"; **Download** is gone; nothing was rescanned; **Open folder** shows a loaded FFmpeg's folder, else the download root. On the old code the folder was removed (on Linux) and the window showed it as installed: red on any system
- **PATH** View → FFmpeg… → **Download FFmpeg 9.0.2** → while the bar moves, the folder `9.0.2` appears in the download folder (a second copy of the program finished the same download) → when this download ends: red "FFmpeg 9.0.2 appeared in the download folder meanwhile. That folder is kept and is used; this download is not. Press Rescan, or restart if FFmpeg is loaded." → the Download button is gone → **Rescan** → the window shows the found FFmpeg as after any download (used now, or after a restart when one was already loaded)
- **TEST** t4802 (`src/apps/kt-app/src/reach_tests.rs`)
#### Scenario: The whole hash can be read, selected and copied
- **WHEN** the FFmpeg window offers the download, and after an install succeeded; in a left-to-right language at the window's least width (400), and in Arabic
- **THEN** under the sentence with the shortened hash the whole SHA-256 stands in monospace — in a left-to-right language the pointer can select it, in Arabic it is not selectable, as the style's rule says — and beside it a **Copy** button ("Copy", the word of Preferences' code row) whose hint is in the status line when it is hovered; **Copy** puts exactly those 64 characters on the clipboard in every language, whatever width the label took; no hover is needed and the field takes no typing; the window's default width (560) and least width (400) are what they were
- **PATH** View → FFmpeg… → under "Download gets … checks SHA-256 4d2060a8b34a940a…" the whole hash stands in monospace, **Copy** beside it → press Copy → the pasted text is the 64 characters → (a left-to-right language) drag over the hash, or double-click it → Ctrl+C → the same 64 characters → after a successful download the same under "SHA-256 … matches"
- **TEST** t5103 (`src/apps/kt-app/src/reach_tests.rs`, the scenes of t950 and t952: the copy is read from the context's output — the frame's `OutputCommand::CopyText`, no widget's state); t950's and t952's own checks name the place
