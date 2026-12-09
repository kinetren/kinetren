# Design: frame-hold-kinds

> DESIGN ONLY, revision 1 (2026-12-05), base orch `bca9f4ce`. The owner's H30 with Q90 (G20).

## Context

- `insert_frame_hold` (`src/apps/kt-app/src/app.rs` ~7341) builds `Command::FrameHold { id, at, hold, hold_id,
  hold_group, rest }`. The apply (`model.rs` ~2866) slices the event at `at`, pushes `frame_hold_piece`, and pushes the
  rest shortened by the hold, so the event keeps its total length.
- `frame_hold_piece` (`project.rs` ~2720) is `clip_slice` with `source_in` at the held frame and its warp slot at rate
  0. The chain, masks and curves are COPIES.
- The menu hides the item for a composition (`timeline.rs` ~6853).
- `FRAME_HOLD` = 2 s ("the owner gave no number").
- Speed: `rate` keys and every curve live in the MATERIAL domain (R.33, R.57). A pause of timeline time at one material
  point cannot be written as material-domain keys; that is why the hold is a piece today. The map is
  `clip_material_at` / `source_progress` (`warp.rs`).
- `save-frame` (designed, not built): D1 renders a frame by the export's pass; D13 puts a still card into the bin with
  `still_of` and a sync row Off / Automatic / By hand.

## D1. The synced kind: a hold inside the event's map

```text
ClipEvent.holds: Vec<Hold>     // sorted, non-overlapping; empty = not written
Hold { at: Tick /* material */, len: Tick /* timeline */ }
```

- The map from timeline time to material gains pauses. Walking the event's timeline from its start, the warp's map runs
  as today until the material reaches `at`; then the material stands at `at` for `len`, and then goes on.
  `clip_material_at` and `source_progress` (P) take the pauses. `consumed_abs` (A) does not grow over a pause: the
  resampler consumes nothing, so the sound is silence (R.57's floor rule, t1638).
- Everything keyed by material, which is every curve, mask key, generator curve and published override, reads the same
  value over the whole pause. So the held frame is the event's frame at that moment with its look at that moment, and
  every later edit of the event reaches it.
- **A composition instance** holds the same way: the instance's map gives the reel time, so the reel's time stands for
  `len`. Every event inside shows its frame at that reel time, and any edit inside reaches the hold.
- **Split, trim, move, reverse** (`clip_slice`): a hold stays with the material point it holds. It goes to the piece
  whose material range contains `at`; a trim that cuts the held point off removes the hold (the edit's own undo step
  takes it back). Reverse mirrors `at` with the span. Holds are tested in t273's scan of the one rule of a piece.
- **The event's length**: the hold adds `len` to the timeline extent of the material it covers. The command decides what
  the length becomes (D3).

## D2. The picture kind

The frame at `at` is rendered by `save-frame` D1 at the project's size and written into `<project> frames/` (D13). It
becomes a still media with `still_of` (sync Off), and the event is split there with a 2 s still event between the halves,
linked into the event's group. It never changes. The still card's row can later turn it into a synced picture (D13), which
re-renders when the moment changes. That is the Q90 pair for a picture, with nothing more in the timeline menu.

The render is a job (`save-frame` D8): until it lands, the menu item shows its progress in the status line
(checklist 35). The edit is applied in one undo step when the picture exists. A failure says why, and nothing is changed.

## D3. Insert or overwrite: the ripple mode decides

- **Ripple off** (the default): the hold takes the next `len` of the event. For the synced kind the hold eats the
  event's tail, so its timeline end stays (as today, rule 20). For the picture kind the right half is shortened by
  `len`. Nothing outside the event moves.
- **Ripple on** (`ripple-and-trim-modes`' `ripple_plan`): the hold is inserted; the event's end moves by `len`, and
  what follows on the affected tracks moves with the ripple mode's rules.
- **Linked partners** (the A/V pair): the same hold on each partner the playhead crosses, as today, in one step. A
  partner's audio is silence over a synced hold; a picture hold leaves a gap in the audio partner (ripple off) or
  inserts silence (ripple on).
- **The name**: "Hold frame at playhead ▸ Synced / As a picture" — the menu opens where the person right-clicked, the hold
  lands at the playhead, so the name says where (rule 18, spec-features' B2 on bb6e4fdf). The status line's hint says it
  before the click: it keeps the event's length, the event's last 2 s no longer play, nothing after it moves (checklist
  34); with ripple on, "inserts 2 s".
  the event" / "inserts 2 s, ripple on"), so the effect is said before the click (checklist 34).

## D4. Copy frame: a still into the clipboard

- "Copy frame" in the preview's right-click menu and the event's menu, with the key Ctrl+Alt+C where the key style
  leaves it free (`control-layouts`: VEGAS and Premiere bindings checked when built).
- It renders the playhead's frame (`save-frame` D1) into a still card (D13 "Into the bin", sync Off). That is one undo
  step: the card. The clipboard holds a `ClipBlock` with one 2 s video event of that still (`FRAME_HOLD`). The status
  line says "Frame copied — paste it with Ctrl+V".
- Paste is the ordinary paste: at the playhead, on the row the paste rules choose.
- What sits under the playhead is what is taken: the whole composite (the version, the format, the composition
  entered), as `save-frame` D2 says.

## D5. Format

`holds` by content, written when not empty (the next free version at the merge). OTIO: a hold is a `LinearTimeWarp` of
0 over its range when the event has no other warp. Otherwise it is carried only in `metadata["kt"]`, and that gets a row
in "What OTIO export loses". The picture kind and Copy frame are ordinary events of a still media.

## Applied (stage 1, 2026-12-06, branch `frame-hold-kinds`)

- **Where the pause is played.** Not in the warp map: the event keeps its holds (`ClipEvent.holds`, sorted, `at` on the
  curves' material axis), and `morph_pass` — the one door of a reel's events to the engine — cuts an event with holds
  into pieces BEFORE the morpher layers (`expand_holds`): the material before, the held piece, the material after moved by
  the hold's time. The held piece is `frame_hold_piece` of the event as it is NOW, every curve first held at its value
  at the frame (`freeze_curves`), so an edit of the event's effects or curves, or inside a composition, reaches it, and
  the engine needed no change: rate 0 already stands the picture and silences the sound (t1638's rule). The first piece
  keeps the event's id; the rest are its pieces (`slice_id` with bit 15, a morpher's number in the low byte), so
  transitions and addresses find them by `same_clip`.
- **Edits carry holds** through the one rule of a piece: `clip_slice` of an event with holds slices its time without
  them and gives the piece every hold its window meets, cut to it (`clip_slice_held`); `shift_curves` moves `at` with the
  keys. A split, a trim, a morpher's cut and a reverse need nothing else. `clip_warp` reads the event's time without its
  holds, so the trim limits and the filmstrip read the material map right; the filmstrip and waveform columns of a hold
  show its frame (`unheld_offset`, no allocation: the holds are kept in order, `holds_valid`).
- **The command** `AddHold { id, at, len }` replaces `FrameHold`: ripple off, the event's last `len` goes as a trim takes it
  (its material and holds), then the hold stands at `at` and the event is as long as before. A hold at a hold's frame
  lengthens it. `frame_hold_piece` stays: it is the held piece's builder.
- **The surface.** One item "Hold frame at playhead" in the event's menu, every kind including compositions, with its key; the
  status-line hint says it keeps the length, the last 2 s no longer play and nothing after it moves (checklist 34). The
  key H at the playhead holds the selected events it crosses, as S splits them (checklist 41); the menu item does the
  same on the selection, the clicked event joining it as Split's item does (rule 17). The submenu "▸ Synced / As a picture" comes
  with the picture kind: a submenu with one line would be a dead step (rule 9). The hold's window is shaded on the event,
  its edges marked, the pause sign in it (no strip of its own, rule 13).
- **Format.** 17 by content (16 is fx-graph-outputs'); the OTIO export carries `holds` in the clip's `metadata["kt"]` with no
  version raise (an older build of ours keeps it as an unknown field), a row in "What OTIO export loses".
- **Waiting.** "As a picture" and "Copy frame" (stage 2) on `save-frame`; insert with ripple on (D3) on
  `ripple-and-trim-modes`. picture-check's `moving_at` over a hold (D6, the t3908 case) is not built: the edit check reads
  the effective events, where a hold is a rate-0 piece, which it already treats as an intended hold.

## Applied (stage 2, 2026-12-09, branch `frame-hold-kinds-2`)

- **The picture is the event alone** (D2 as built). `save-frame` D1 renders the whole composite, which would bake the
  other tracks into a still that then stands on the event's own track. So the render is the played document with only
  that event in it (`frame_hold::alone`), with no transition, layer or camera, and its track plain (no effects, masks,
  level or blend: those still act on the picture where it stands). The export's frame is premultiplied with alpha 0
  where nothing covers it. The picture is written as RGBA PNG (`still::encode_still_alpha`, straight alpha), so a
  picture-in-picture hold leaves the tracks below visible. A saved frame stays RGB (G21).
- **No `still_of` on a hold's picture.** "Update the frame" renders the whole composite, which is not this picture.
  The synced kind is the one that follows. The picture is a plain still media that never changes (t4423b).
- **The edit when the picture lands**, one undo step, built against the model as it is then:
  - The card first, then a `Split` of each held event at the moment. Each group's right halves go into a new group, as
    Split's key does. An event held on its first frame is its own right half, and joins its split partner's new group
    by `LinkClips`, so a J or L cut does not take the partner's left half along.
  - Ripple off: each right half gives its last `len` (`TrimEnd`) and moves past the hold, one `MoveClip` per group.
  - Ripple on: `ripple_plan` at the moment over the split preview moves the right halves and what follows.
  - The picture event goes in the gap, linked with the left half.
  - An event the moment no longer crosses is refused, said, and nothing changes.
  - One video event at a time: a picture of audio is said to need a video event.
- **Synced with ripple on** (3.1b): `AddHold { insert: true }` grows the event by the hold, after `ripple_plan` moved
  what starts at the moment. An event held on its first frame starts there, so the ripple's point is one tick later.
- **Copy frame** is `save_frame_into_bin` with `FrameSave::copy`. When the card lands, a `ClipBlock` of one 2 s video
  event of it goes onto the clipboard, and the status line names the paste key. The entries are the preview's menu,
  the event's menu and `Cmd::CopyFrame`: Ctrl+Alt+C in our style. The other styles' own lists were not checked for
  it, so it is unbound there.
- **The clipboard names its media by content** (found-defects 943, spec-features' B1). An undo frees a media id
  (`next_media_id` is max + 1), and the next import takes it. So the clipboard keeps the records its events named when
  copied (`clipboard_media`), Copy frame's card and every ordinary copy alike. A paste then goes to the same file: the
  id if it still names it, else the document's record of that file, else the file added back with its still origin,
  in the paste's own step. A copied composition that is gone refuses with the reason.
- **Refusals name their cause** (spec-features' B2, A4). An event of a composition expanded in place says to open the
  composition, because its address is not the played document's and the render cannot find it. An event trimmed
  shorter than the hold while the frame rendered says so.
- **Names and hints** (A1, A3, A2). In an event's menu the row is "Copy the frame shown": it copies the preview's
  frame, not that event's. Without a project file, the hints of As a picture and Copy frame say before the click that
  the project must be saved. The key stays unbound in the borrowed styles: no program there gives a key to a copy of
  the frame into a clipboard of events.
- **Progress**: both renders are `save_frame`'s job, said over the preview with its cancel (checklist 35). A cancel or
  a failure drops the pending hold or copy.
- **The submenu**: "Hold frame at playhead ▸ Synced H / As a picture". Each hint says what happens to the length,
  with ripple off and with ripple on (checklist 34).

## D6. Class walk — "a frozen moment, and whether it follows what it froze"

| Place | Today | Here |
|---|---|---|
| Hold frame at playhead | a copied piece, follows nothing | synced (the event's own pause) or a picture of the event alone |
| speed 0 of a whole event (R.57) | the event's own rate | unchanged: it IS the event, already synced |
| a saved frame / still card (`save-frame` D13) | classic or synced picture | the picture hold and Copy frame use it |
| a composition's frame | refused for a hold | both kinds hold |
| picture-check's "intended hold" (`moving_at`) | a hold or speed 0 is not "frozen footage" | a synced hold is a pause of the map: `moving_at` must answer "intended" over it, a case in t3908 |

## Rejected

- **Keeping the copied piece as a third kind**: it follows nothing and is neither of his two kinds.
- **Writing the pause as rate keys**: curves are in the material domain, so a pause at one material point has no key
  form.
- **"Insert" always**: he asked why insert; the ripple mode is the place where the person says whether edits push.
- **A second dialog for the kind**: one submenu.
