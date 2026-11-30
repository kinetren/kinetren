# Tasks: deadline-thread-priority

> Found-defects 933's follow-up. Tests t4174–t4178. Areas:
> - new crate `kt-prio`
> - `kt-time` (`prio` hooks; one line in `sched.rs`'s spawn)
> - PLAYER (the spawns of `player.rs`), `render_cache.rs`, `copies.rs`
> - kt-app `audio_out.rs`, `bg.rs`, the performance panel
> - the release guard
>
> Beside `rest-is-said` it is a text merge: both touch the same spawns.

## 0. Notes

- [x] 0.1 proposal, design (D1–D9), deltas `transport`, `audio-render`; `openspec validate deadline-thread-priority --strict`

## 1. The hooks and the background

- [x] 1.1 `kt_time::prio`:
  - `enum Want { Device, Render, Background }`
  - `install(&'static dyn Prio)`
  - `ask(Want) -> Got`, a no-op by default
  - `Got` is said in the trace (`Ev::Priority`: want, got, reason)
- [x] 1.2 `kt-prio`: `setpriority` +10 / `BELOW_NORMAL` for Background, its read-back; t4176
- [x] 1.3 the threads of D6's "lowered" rows call `ask(Background)` at their start
- [x] 1.4 t4117's table gains the class column: a new actor without one is red

## 2. The device and the render

- [x] 2.1 `kt-prio::dbus`: the one-call client; rtkit and the portal (`/.flatpak-info`); `RLIMIT_RTTIME` from `RTTimeUSecMax`;
  `sched_setscheduler` tried first; t4175 (the marshalled bytes against stored ones)
- [x] 2.2 the render thread asks `Render` at its start (Linux nice by rtkit; Windows MMCSS through `LoadLibraryW("avrt.dll")`,
  HIGHEST without it)
- [x] 2.3 (t4177 compiled for Windows only on the CI runner: this host has no Windows target) the callback stores its tid; `audio-output` asks `Device` for it after each open; the read-back in the trace; t4174,
  t4177 (the Windows read-back on the CI runner)
- [x] 2.4 `KT_THREAD_PRIORITY=off|nice`; the PE guard's avrt line in `dist_guard`

## 3. Say it and measure it

- [ ] 3.1 the performance panel's "Audio priority" line; t4178 with its PATH
- [ ] 3.2 `Ev::RenderPass.c`: the processor wait of the pass from `schedstat` (Linux); `kt-cli preview` prints p50/p99/max
- [ ] 3.3 D8 on a bare-metal host (steal < 2 %), four runs × two loads; the table into design D8; the default decided by it
- [ ] 3.4 the idle check on the heavy showcase (no new wake at rest)

## 4. Close

- [ ] 4.1 found-defects 933's follow-up closed with D8's numbers; the cpal report (D3) sent upstream by the owner or noted
- [ ] 4.2 What's new: "playback keeps its sound while the computer is busy with other work"
- [ ] 4.3 owner check row (D9); `finish.sh` (orchestrator), version in the report
