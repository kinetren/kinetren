//! A click's count kept to ONE gesture (found-defects 817).
//!
//! egui counts a click as a triple when the click two before it fell within twice the double-click
//! window, wherever that click was: only the distance to the LAST click is checked. The program
//! widens that window by its busy frame (`KeyClock::widen_clicks`, up to 1.3 s, so a triple spans
//! 2.6 s), and under load a click on the effects window's "Done" 2.5 s before a double click on an
//! event made that double click a triple — no window opened, a region was set over the event and
//! the cursor jumped to its start. egui's `double_clicked()` is false on a count of three, so every
//! double-click gesture of the program lost its double the same way.
//!
//! Here a triple is a triple only when the click before it was itself a double; otherwise the click
//! is a double when it follows the click before within the window, as egui judges a double. Every
//! double and triple click in the program is read through [`double`] and [`triple`].
//!
//! A press or a release is judged where it happened (found-defects 924): egui decides what is under a
//! button by the pointer's LAST position in the frame, so a slow frame that reads a move to the ruler, a
//! click and a move away gave the click to whatever the pointer went to. [`hold_back`] leaves the moves
//! after a button's event for the next frame.

use eframe::egui;
use std::cell::Cell;

#[derive(Clone, Copy)]
struct St {
    /// The effective count of the last primary click, its time and place.
    count: u32,
    at: f64,
    pos: Option<egui::Pos2>,
    /// The effective count of this frame's primary click (0 — none).
    now: u32,
}

thread_local! {
    static ST: Cell<St> = const { Cell::new(St { count: 0, at: f64::NEG_INFINITY, pos: None, now: 0 }) };
}

/// Read this frame's primary click once, before any widget asks (`draw_all`).
pub fn begin_frame(ctx: &egui::Context) {
    use egui::PointerButton::Primary;
    let (delay, dist) =
        ctx.options(|o| (o.input_options.max_double_click_delay, o.input_options.max_click_dist));
    let (clicked, egui_count, time, pos, releases) = ctx.input(|i| {
        let p = &i.pointer;
        // a slow frame reads several clicks of one gesture at once (found-defects 1011)
        let releases = i
            .events
            .iter()
            .filter(|e| matches!(e, egui::Event::PointerButton { button: Primary, pressed: false, .. }))
            .count() as u32;
        let count = if p.button_triple_clicked(Primary) {
            3
        } else if p.button_double_clicked(Primary) {
            2
        } else {
            1
        };
        (p.button_clicked(Primary), count, i.time, p.interact_pos(), releases)
    });
    ST.with(|s| {
        let mut st = s.get();
        if !clicked {
            st.now = 0;
            s.set(st);
            return;
        }
        let near = match (st.pos, pos) {
            (Some(a), Some(b)) => a.distance(b) < dist,
            _ => true,
        };
        let follows = time - st.at < delay && near;
        st.now = effective_in_frame(egui_count, st.count, follows, releases);
        let since_us = if st.at.is_finite() { ((time - st.at) * 1e6).max(0.0) as u64 } else { u64::MAX };
        // who holds it (found-defects 924: a ruler click made no seek and the trace could not say whose it
        // was): the widget egui gave it to, 0 — none; where it fell, and the order of the layer on top there
        let widget = ctx.interaction_snapshot(|i| i.clicked).map_or(0, |id| id.value());
        let place = pos.map_or(0, |p| {
            let order = ctx.layer_id_at(p).map_or(0, |l| l.order as u64 + 1);
            order << 32 | (p.x.max(0.0) as u64 & 0xffff) << 16 | (p.y.max(0.0) as u64 & 0xffff)
        });
        kt_time::trace::ev(kt_time::trace::Ev::Click)
            .id(widget)
            .cause(place)
            .a(egui_count as u64)
            .b(st.now as u64)
            .c(since_us)
            .aux((delay * 1000.0) as u32)
            .emit();
        st.count = st.now;
        st.at = time;
        st.pos = pos;
        s.set(st);
    });
}

/// The count of a click from egui's count, the count of the click before and whether this click
/// follows that one within the double-click window: pure, for t3130.
pub fn effective(egui_count: u32, before: u32, follows: bool) -> u32 {
    match egui_count {
        3 if before == 2 => 3,
        3 if follows => 2,
        3 => 1,
        n => n,
    }
}

/// [`effective`] for a frame that read `releases` clicks at once (found-defects 1011): under load
/// the live `select`'s triple click came as its first click in one frame and the second and third
/// in the next, and that frame, counted as one click after a single, was a double (an effects
/// window opened, no region). The clicks of one frame follow each other; the frame's first follows
/// the click before as [`effective`] judges it. Never above egui's own count. Pure, for t3752.
pub fn effective_in_frame(egui_count: u32, before: u32, follows: bool, releases: u32) -> u32 {
    if releases <= 1 {
        return effective(egui_count, before, follows);
    }
    let chain = if follows { before + releases } else { releases };
    chain.min(egui_count).min(3)
}

fn now() -> u32 {
    ST.with(|s| s.get().now)
}

/// The widget was double clicked: egui's double, or egui's triple whose first click belonged to
/// another gesture.
pub fn double(r: &egui::Response) -> bool {
    r.double_clicked() || (r.triple_clicked() && now() == 2)
}

/// The widget was triple clicked: three clicks of one gesture.
pub fn triple(r: &egui::Response) -> bool {
    r.triple_clicked() && now() == 3
}

/// Keep `events` up to the first pointer move (or the pointer leaving) that follows a button's press or
/// release, and return the rest for the next frame, in order: within one frame a button is judged at the
/// pointer's last position, so a move after it would move the button with it (found-defects 924).
pub fn hold_back(events: &mut Vec<egui::Event>) -> Vec<egui::Event> {
    let Some(button) = events.iter().position(|e| matches!(e, egui::Event::PointerButton { .. })) else {
        return Vec::new();
    };
    match events[button..].iter().position(|e| matches!(e, egui::Event::PointerMoved(_) | egui::Event::PointerGone)) {
        Some(k) => events.split_off(button + k),
        None => Vec::new(),
    }
}
