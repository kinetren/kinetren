## ADDED Requirements

### Requirement: Ctrl+drag of an event's edge stretches its time
A press on an event's edge with Ctrl held (and neither Shift nor Alt) SHALL start a stretch, decided at the press: the
event SHALL keep showing the same material, its speed SHALL follow the new length (the right edge keeps the start, the
left edge keeps the end), and its curves, holds and generator animation SHALL stay over the same moments of its
picture; holds SHALL keep their length. The linked partner SHALL stretch the same way, so the pair keeps one length and
one speed. With several events selected, each selected event's same edge SHALL move by the same delta, each with its
own speed. An event without a speed slot SHALL get a Slowed slot at its chain's head in the same undo step; one with a
speed slot SHALL have that slot's speed rewritten. The magnet SHALL stay on during a stretch. The stretch SHALL stop at
32× and 0.01× with the edge drawn red and the reason in the error style; a frozen frame SHALL be trimmed instead,
and the status line SHALL say why. While dragging the status line SHALL show the speed it will set; an event whose own
speed is not 1× SHALL wear a speed chip after its name. Every kind of event with material (a file, a composition, a
generator, a title) SHALL stretch; morpher blocks and camera events SHALL keep their plain resize.
Why: the owner, kkt-26.12.07 line 6 (J4): "like in sony vegas - ctrl+dragging an event's edge gives either slowing
or speeding of the event"; F-SPD-001's missing half — the speed set the length nowhere, and a person did `length ÷ rate`
by hand.

#### Scenario: Ctrl+drag of the end slows the event and keeps its picture
- **WHEN** a 4 s event of a 10 s file (source_in 2 s), with a blur key at its middle and no speed slot, gets its right edge Ctrl-dragged to 8 s
- **THEN** one undo step: the event is 8 s long, starts where it did, has a Slowed slot at its head with rate 0.5, still shows the file's 2–6 s, and the blur key stands at its new middle (4 s into it); the chip reads ×0.50; Ctrl+Z gives back the 4 s event with no slot
- **PATH** hold Ctrl, press the event's right edge → drag right → the status line reads "Speed 0.50×" → release → the event is twice as long, the chip ×0.50 after its name, the filmstrip shows the same frames spread out
- **TEST** t4458 (`src/apps/kt-app/src/stretch_ui_tests.rs`), t4459 (`src/libs/kt-model/tests/stretch.rs`)

#### Scenario: The left edge keeps the end; the pair stretches together
- **WHEN** a linked video+audio pair at 10–14 s with Slowed+Reverb at rate 1 gets its LEFT edge Ctrl-dragged to 12 s
- **THEN** both events are 12–14 s, both slots read rate 2 (the reverb rows untouched), the audio partner kept one length with the video; a hold at the event's middle kept its length and stands at the new middle
- **PATH** hold Ctrl, press the left edge of the video → drag right to 0:12 → release → both rows are half as long, ending where they did, chips ×2.00
- **TEST** t4460 (`src/libs/kt-model/tests/stretch.rs`), t4461 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: The limits are said, a freeze is trimmed, Ctrl later is the magnet
- **WHEN** an event at rate 8 is Ctrl-stretched to a fifth of its length; separately a freeze-frame event (rate 0) is Ctrl-dragged; separately a plain edge drag has Ctrl pressed after it began
- **THEN** the first stops at rate 32 with its edge drawn red and an error-style hint naming 32×; the second is a plain trim and the status line says a frozen frame has no speed to change; the third is a trim with the magnet off, as before
- **PATH** hold Ctrl, press an edge → drag far in → the edge stops, red, "the speed limit is 32×" → release; a frozen event → hold Ctrl, drag its edge → it trims, the status line says why
- **TEST** t4462 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: A stretch with auto-ripple armed
- **WHEN** auto-ripple is armed; an event's end is stretched inward, then outward; then two selected events' ends are stretched outward; then an event's start is stretched
- **THEN** the inward end closes up what follows by what it gave; the one outward end pushes the next event by what it took; the two outward ends are refused with the reason in the error style and the project and its undo depth do not change; the start's stretch keeps the end, and nothing after it moves
- **PATH** arm auto-ripple → Ctrl+drag an event's end in: the next event follows → Ctrl+drag it out: the next is pushed → Ctrl+click two events, Ctrl+drag one end out: the status line in red says why, nothing moves → Ctrl+drag an event's start: what follows stays
- **TEST** t4466 (`src/apps/kt-app/src/stretch_ui_tests.rs`)

#### Scenario: A selection stretches together, each by the same edge delta
- **WHEN** three selected events of 2 s, 3 s and 4 s (rate 1) get the right edge of the first Ctrl-dragged by +1 s
- **THEN** one undo step: they are 3 s, 4 s and 5 s, with rates 2/3, 3/4 and 4/5; their starts unchanged
- **PATH** Ctrl+click three events → hold Ctrl, press the first one's right edge → drag right a second → all three right edges move together → release
- **TEST** t4463 (`src/apps/kt-app/src/stretch_ui_tests.rs`)
