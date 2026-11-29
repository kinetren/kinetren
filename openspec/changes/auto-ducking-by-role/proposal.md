# Proposal: auto-ducking-by-role

> DESIGN ONLY (spec session), revision 4 (2026-11-29) from his answer to Q74 (`kkt-26.11.29` E1, E2); revision 2
> (2026-11-22) from the owner's whole item (`kkt-26.11.20b` B5). Registry
> `v26.10-index.md` N3, round R.75. Note F-AUD-007. Tests reserved: t3911–t3918.

## Why

The owner, `docs/ktprompts/v26.10.txt` lines 84–88, whole:

> Также хотелось бы в функции что-то типо: Авто-мут трека(-ов) аудио во время основного контента, т.е.
> вступление-заголовок1-контент-заголовок2-контент2-заголовок3 и т.д.,
> во время контента звук контента и задний звук, а во время заголовка может быть либо автоматом усиление заднего звука
> или мут заднего звука и размут заголовочного звука. можно это всё руками проставлять (т.к. звуки разные и т.д.) а можно
> какую-то штуку придумать, чтобы оно автоматом могло туда-сюда переключаться.
> Эта функция может быть по другому в редакторах устроена и называется - лучше как у них сделать, я могу чего-то не
> знать и сузить смысл.).
> мне казалось у нас даже какой-то код дакинга есть

His answers: 2026-10-30, question 10 — "п.1. по типу клипа. еще должен сказать - что у нас дакинг сделан как-то вообще не
интуитивно понятно... очень не очевидно что и куда крутить чтобы было более-менее нормально, и ощущение что у нас на
грани возможностей он работает... очень втупую сделан дакинг у нас." 2026-11-22 (`kkt-26.11.20b.txt` line 16): "наверное
имеется ввиду несколько дорожек а не две. ну и да ручные правки тоже полезны. а вообще мне кажется там в моем тексте
понятно было что написано а ты подрезал суть".

What the item asks, read whole: a video runs in SECTIONS (intro, title 1, content, title 2, content 2…). During a
content section one hears the content's sound AND the background. During a title section either the background is
raised automatically, or the background is muted and the title's own sound is unmuted. This can be set by hand,
since the sounds differ, or switched automatically. Name and build it as the editors do. And (2026-11-29, `kkt-26.11.29.txt` lines 4–5, whole): "я читаю твои варианты ответов так, будто бы ты хочешь привязаться к конкретному типу события=Text. Это крайне не допустимо и более я таких предложений от других агентов слышать не хочу, это прямое сужение функций программы." "думаю вариант "только помеченное" - это минимум. А вообще - нужно думать как пользователь - чтобы ему максимально просто было делать такую вещь, без сложностей и узких вещей."

Today: R.65's compressor with a key input, keyed by ONE track, set by threshold, ratio, attack and release; nothing
knows where the titles are.

## What Changes

- **Auto-ducking** (the industry's name: Premiere's Essential Sound "Ducking", Resolve's "Ducker") on a background
  track, as one section of its track window with two rules in the person's terms:
  - **During content**: the background goes down by N dB under the content's sound (default −12 dB) and comes back in
    the pauses (Fade, ms). The content's sound is the key: **several tracks** ticked in a list, and/or every event
    of a role (Dialogue, Music, Effects, Ambience, Title sound) wherever it lies.
  - **During titles**: one choice — **Raise the background** by N dB (default +6 dB), or **Mute the background** (the
    title's own sound plays; a title sound muted outside titles is unmuted there), or **Leave it**. A section is the span of whatever carries the role (Title by default, any role of his): an event of any kind, a track, a range marker or an area, with fades of its own.
- **Sections come from the edit, not from loudness**: the sections are what the person MARKED, on anything (design D3), content is
  heard from the keyed tracks and roles; moving a marked thing moves its section; nothing is "generated" and left stale.
- **Hand edits stay useful**: the automatic gain is drawn as a band on the background events; the person's own level
  keys on those events add to it (dB on top), so a hand fix at one spot survives every re-edit; "Convert to volume
  curve" bakes the band when the person wants only hand keys.
- **Roles** on anything a person can point at — events of every kind, tracks, range markers, areas — built-in and his own;
  marking is one gesture (a track chip, the selection's menu, a region, a brush; design D9) and what is marked is seen.
- **The R.65 compressor stays the device** (one widget, rule 24): the content rule writes its rows; its own rows are
  visible, dimmed, under "Details".

## Capabilities

### Modified Capabilities

- `audio-fx`: a key made of several tracks and/or roles; the section gain from the spans of what is marked with a role, any kind; the hand level
  adding to the automatic gain.
- `ui-reach`: roles; the Auto-ducking section with its two rules; the band; Convert to volume curve.
- `project-format`: roles, multi-track and role keys, the title rule by content.

## Impact

- kt-model: `AudioRole` on tracks and events; `SidechainKey::Set { tracks: Vec<TrackId>, roles: RoleSet }`;
  `Ducking { content: {reduce_db, fade_ms, key}, titles: TitleRule::{Raise(db), Mute, Leave}, title_fade_ms }` on an
  audio track; role spans from marked things of any kind (`Project::role_spans`, indexed); roles on range markers and areas.
- kt-engine: the key mix of several tracks/roles per window; the section gain as a deterministic envelope from the
  role spans (no state), multiplied into the background's track stage; the hand level of the events is summed in dB
  after it.
- kt-app: the track window section, the role chip on headers, the selection's Role menu, the ruler's "Mark the region as", the role brush, the role strip on events, the band (analysis lane, cached by content), i18n ×5.
- Format: the next free `.kt` version by content; OTIO: a planned row (a foreign editor plays the background flat).
- Idle: nothing runs at rest; the band is computed once per content hash on a background lane.

## Questions to the owner

None. Q74 (what counts as a title) was answered 2026-11-29 (`kkt-26.11.29.txt` lines 4–5, E1 and E2): "только помеченное" as
the minimum, made as simple as possible for the person, and no option keyed to one event kind (design D3, D9).
