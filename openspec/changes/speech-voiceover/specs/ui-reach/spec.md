## ADDED Requirements

### Requirement: A narration is typed, placed and fixed where the person works
A script SHALL be made from the bin card menu "New script" and typed in the Script view of the Text
panel; "Place script at playhead" SHALL put one voice event per paragraph on the chosen audio track;
editing a sentence and leaving it SHALL re-speak only it and apply the new length into the free room before the next event (never moving or covering it) in one undo step; the voice event's head in the chain strip SHALL show its voice and pace; an
unknown word SHALL be underlined in the error style and take a typed pronunciation; no new window SHALL
be added. At rest the Script view SHALL cost no work.
Why: the owner — the videos are made in this editor and the voice is inside it; UI rules 16, 20, 22.

#### Scenario: From a typed script to a voice on the timeline
- **WHEN** a script of two paragraphs is typed in the Script view and placed at the playhead, then played
- **THEN** two voice events appear on the voice track with waveforms; while playing the heard word is lit in the panel
- **PATH** right click on the bin → "New script" → the Text panel opens on an empty Script view → type two paragraphs → each left sentence shows "speaking…" and then its waveform-ready mark → right click on the track header → "Place script at playhead" → two voice events with waveforms on the track → Space → the lit word walks through the text
- **TEST** t4324 (`src/apps/kt-app/src/reach_tests.rs`), planned live scenario `voiceover` (t4331)

#### Scenario: A sentence re-spoken longer takes only its free room
- **WHEN** the second sentence of the first paragraph is extended by a clause and left, then Ctrl+Z
- **THEN** only that sentence is spoken again; the first voice event grows up to the second voice event and shows the rest as an overflow with "Make room" and "Faster"; nothing else moves; Undo restores the text and the length in one step
- **PATH** click into the second sentence in the Script view → type ", and it keeps your pauses" → press Enter → the sentence shows "speaking…" over its span on the event → the event's right edge moves out to the next voice event and a hatched overflow stands past it with "Make room" and "Faster" → Ctrl+Z → the old sentence and the old length are back
- **TEST** t4325 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Voice and pace on the event's head
- **WHEN** a voice event is selected, another voice picked with its sample played, and the pace set to 1.2
- **THEN** every sentence of the script is re-spoken in the new voice and pace (their take keys changed); a pitch change is offered as the ordinary Pitch effect of the chain, not a voice field
- **PATH** click a voice event → the chain strip head shows "Voice: Heart · Pace 1.0" → click the voice name → the voice list with a play button per voice → click play beside "Emma" → a short sample sounds → click "Emma" → the sentences show "speaking…" one by one → drag Pace to 1.2 → the event shortens when the takes land
- **TEST** t4326 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: An unknown word gets a pronunciation
- **WHEN** a sentence contains a word no dictionary knows, the person right-clicks it and types its sound
- **THEN** the word is underlined in the error style with a hint naming it; after the pronunciation is typed the underline goes, the sentence is re-spoken and the mark `[word](/…/)` is stored in its text
- **PATH** type "Kinetren is fast." in the Script view → leave the sentence → "Kinetren" is underlined red, the status line says the word is not in the dictionary → right click on it → "Say it like…" → type "KIN-eh-tren" or phonemes → Enter → the underline goes and the sentence shows "speaking…" → the new take plays the word as typed
- **TEST** t4327 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: The Script view at rest
- **WHEN** the live `idle` scene opens the Script view on a 120-sentence script, pauses and moves the mouse over the text
- **THEN** no work counter moves but the hover frames; no synthesis job starts
- **TEST** t4330 (`src/scripts/live/idle.py`)

### Requirement: A narration is synced on the timeline
A voice event SHALL show its words at their times; a word SHALL be edited in place on the timeline and dragged to the moment it
belongs to; a sentence SHALL be pinned to an event or a marker and follow it; "speak along" SHALL lay sentences out at the moments a
key is pressed during play; a re-spoken sentence SHALL take its new length only into the free room before the next event of its track,
the rest drawn as an overflow with "Make room" and "Faster"; nothing SHALL move or overlap by itself.
Why: the owner, `kkt-26.11.30.txt` lines 20–21: "the voiceover will be very hard to synchronize in its current form, are there options to improve the
control? maybe another approach?"; "let the new length stand but it itself does not grow back there and does not crawl over anyone".

#### Scenario: A longer sentence and its overflow
- **WHEN** a sentence with 0.4 s of room after it is re-worded to be 1.0 s longer, then "Make room" is pressed; and another is made shorter
- **THEN** the event grows by 0.4 s and shows a 0.6 s overflow, nothing else moved; "Make room" moves the later voice events by 0.6 s in one step; the shorter one leaves a larger gap and moves nothing
- **TEST** t4407 (`src/libs/kt-model/tests/speech.rs`)

#### Scenario: Drag a word to its shot, speak along
- **WHEN** the person drags the word "Here" of a sentence onto a cut, then plays and presses the place key four times for four sentences
- **THEN** the sentence moves so "Here" starts at the cut; the four sentences start at the four presses, none overlapping
- **PATH** the voice event shows its words → drag "Here" to the cut on the video track → the status line says "Here → 0:12.4" → release → the word stands at the cut → Script view › Speak along → Play → press Enter at four moments → four voice events start there
- **TEST** t4408 (`src/apps/kt-app/src/reach_tests.rs`)
