# Proposal: bin-alt-playhead

## Why

The owner, kkt-26.12.06 I1 (verbatim in `docs/ktprompts/kkt-26.12.06.txt`): "нет это говно... сделай заметку для агентов
что вот эти все пункты меню в таких простых вещах не применимы, совсем очевидно же что можно зажать какую-нибудь кнопку и
поставить по началу к курсору. ВРОДЕ БЫ Я ДАЖЕ ПРОСИЛ ТАК И СДЕЛАТЬ. ЧТОБЫ БЫЛА КНОПКА ДЛЯ НАЧАЛА И КНОПКА ПО КОНЦУ!!!!"
On 18.11 (kkt-26.11.18b line 32, U9) he said "а если прожали alt то начало события будет под курсор", and it was built as
"under the mouse". "Курсор" in his words is the timeline's cursor, the playhead.

## What Changes

- Dragging a bin card or a file from the system over a track: Alt puts the clip's start at the playhead, Alt+Shift its
  end; the track follows the mouse; the ghost stands there before the release; the status line says so (×5).
- Without a modifier the scrubbed moment still lands under the mouse. "Place at playhead" stays as a second way.
- The guide's getting-started and shortcuts lines; kt-app's UI checklist item 41.

## Capabilities

### Modified Capabilities

- `ui-timeline`: the bin card's landing with Alt and Alt+Shift.

## Impact

kt-app (`timeline.rs` `BinLanding`, `app.rs` system drops and the X11/Windows modifier read), catalogs ×5, the guide.
t3118 is inverted by the owner's decision.
