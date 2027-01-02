//! One build per project version, shared (edit-without-rebuild, the engine audit of 2026-11-08 M1).
//!
//! An edit used to be built by every consumer on its own: the UI thread built a video renderer, the
//! `audio-build` thread an audio one, prefetch its own pair, the probe (meters, the loop's pinned head)
//! another — 2 audio and 2–3 video builds per edit, 88 ms of them on the UI thread on the owner's 1974
//! events (release, `kt-cli edit-cost`). Now the player's `engine-build` thread builds the version
//! once, in one revisions scope (each reel resolved once) and with the last build's per-event state
//! reused (`incremental::BuildMemo`), and publishes a [`Built`]: the audio render thread swaps to its
//! audio renderer, prefetch and the probe read it, the preview composes with its video renderer.
//!
//! Rules:
//! - Nothing waits for a build on the UI thread. `Player::set_project` stores the `Arc<Project>` and
//!   wakes this thread; the UI's readers (the grid, the coverage bars) see the last published build.
//! - A frame is composed only by the renderer of the state it was asked for: the compose thread waits
//!   for that build ([`Builds::wait_current`]), never the UI.
//! - A build is asked by a WANT: a project version, or the same version with new source facts (a
//!   source raised or replaced). The thread always builds the newest want; the ones in between are
//!   never built.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use kt_model::Project;

use crate::audio::AudioRenderer;
use crate::video::VideoRenderer;

/// A published build: what every consumer of one project version reads.
pub struct Built {
    /// The want it answers (`Builds::want_seq`).
    pub seq: u64,
    /// The project version it was built from.
    pub version: u64,
    pub project: Arc<Project>,
    pub audio: Arc<AudioRenderer>,
    pub video: Arc<VideoRenderer>,
    /// What is heard (`program::sound`), where the document has a program stage: the stage compares it
    /// with what it was measured on.
    pub sound: Option<u64>,
    /// What this build walked and derived (`kt_time::cost`, on the builder thread): an edit's
    /// `EventDerive` is the events it touched.
    pub cost: kt_time::cost::Costs,
}

pub(crate) struct Want {
    /// The newest project the model handed over. Also the player's stored project
    /// (`Player::project`): a value edit that moves no plan (law P) replaces it in place.
    pub project: Arc<Project>,
    pub version: u64,
    pub seq: u64,
    /// A generator's value edit asked its OTHER addresses resynced (frame-work-by-edit, found-defects
    /// 190): the reel sources whose memoized composites it stales. `None` — nothing asked.
    pub gen_resync: Option<Vec<kt_cache::SourceId>>,
}

pub(crate) struct Builds {
    pub want: Mutex<Want>,
    want_cv: Condvar,
    built: Mutex<Arc<Built>>,
    built_cv: Condvar,
    built_seq: AtomicU64,
    /// A test's hold of the builder before it builds (`Player::gate_builds`).
    gate: Mutex<bool>,
    gate_cv: Condvar,
    pub stop: AtomicBool,
    /// The builder thread's address (rest-is-said, the review's finding 1): a want hands over to it under `want`.
    builder: Mutex<Option<kt_time::rest::Hand>>,
}

impl Builds {
    pub fn new(first: Built) -> Builds {
        Builds {
            want: Mutex::new(Want { project: first.project.clone(), version: first.version, seq: first.seq, gen_resync: None }),
            want_cv: Condvar::new(),
            built_seq: AtomicU64::new(first.seq),
            built: Mutex::new(Arc::new(first)),
            built_cv: Condvar::new(),
            gate: Mutex::new(false),
            gate_cv: Condvar::new(),
            stop: AtomicBool::new(false),
            builder: Mutex::new(None),
        }
    }

    /// The builder thread's actor, told before the thread runs.
    pub fn builder_is(&self, me: &kt_time::rest::Actor) {
        *self.builder.lock().unwrap() = Some(me.hand());
    }

    /// A want for the builder, said under `want`'s lock before the notify.
    fn hand(&self) {
        if let Some(h) = self.builder.lock().unwrap().as_ref() {
            h.hand("a want");
        }
    }

    /// Ask the build of a new project version.
    pub fn want_project(&self, project: Arc<Project>, version: u64) {
        let mut w = self.want.lock().unwrap();
        w.project = project;
        w.version = version;
        w.seq += 1;
        self.hand();
        drop(w);
        self.want_cv.notify_all();
    }

    /// Ask the same version again: the source facts changed (a source raised or replaced).
    pub fn refresh(&self) {
        let mut w = self.want.lock().unwrap();
        w.seq += 1;
        self.hand();
        drop(w);
        self.want_cv.notify_all();
    }

    /// Ask the builder thread to bring every address of the stored project's generators in line
    /// (a value edit's other instances), `stale` — the reel sources to invalidate with them.
    pub fn want_gen_resync(&self, stale: Vec<kt_cache::SourceId>) {
        let mut w = self.want.lock().unwrap();
        let all = w.gen_resync.get_or_insert_with(Vec::new);
        for s in stale {
            if !all.contains(&s) {
                all.push(s);
            }
        }
        self.hand();
        drop(w);
        self.want_cv.notify_all();
    }

    /// The asked resync with the project it is for (taken: asked once, done once).
    pub(crate) fn take_gen_resync(&self) -> Option<(Arc<Project>, Vec<kt_cache::SourceId>)> {
        let mut w = self.want.lock().unwrap();
        let stale = w.gen_resync.take()?;
        Some((w.project.clone(), stale))
    }

    pub fn want_seq(&self) -> u64 {
        self.want.lock().unwrap().seq
    }

    pub fn built_seq(&self) -> u64 {
        self.built_seq.load(Ordering::Acquire)
    }

    /// The last published build (a pointer clone).
    pub fn latest(&self) -> Arc<Built> {
        self.built.lock().unwrap().clone()
    }

    /// The build of the newest want, waited for (the compose thread, a test); the last published one
    /// if the player stops meanwhile.
    pub fn wait_current(&self) -> Arc<Built> {
        let want = self.want_seq();
        let mut g = self.built.lock().unwrap();
        while g.seq < want && !self.stop.load(Ordering::Acquire) {
            g = self.built_cv.wait_timeout(g, std::time::Duration::from_millis(50)).unwrap().0;
        }
        g.clone()
    }

    pub fn publish(&self, built: Built) {
        let seq = built.seq;
        // the old build is dropped outside the lock, and not necessarily here: a consumer may still
        // hold it, and the last pointer frees it where it goes
        let old = std::mem::replace(&mut *self.built.lock().unwrap(), Arc::new(built));
        self.built_seq.store(seq, Ordering::Release);
        self.built_cv.notify_all();
        drop(old);
    }

    /// The next want to build, waited for; `None` when the player stops.
    pub fn next_want(&self, done: u64, me: &kt_time::rest::Actor) -> Option<(Arc<Project>, u64, u64)> {
        let mut w = self.want.lock().unwrap();
        loop {
            if self.stop.load(Ordering::Acquire) {
                return None;
            }
            if w.seq > done || w.gen_resync.is_some() {
                me.working("a want");
                return Some((w.project.clone(), w.version, w.seq));
            }
            w = me.park_wait(&self.want_cv, w);
        }
    }

    pub fn shutdown(&self) {
        self.stop.store(true, Ordering::Release);
        // the guards in statements of their own: notify under them, or a waiter can miss it
        {
            let _w = self.want.lock().unwrap();
            self.hand();
        }
        self.want_cv.notify_all();
        drop(self.built.lock().unwrap());
        self.built_cv.notify_all();
        self.set_gate(false);
    }

    pub fn set_gate(&self, closed: bool) {
        *self.gate.lock().unwrap() = closed;
        self.gate_cv.notify_all();
    }

    pub fn wait_gate(&self) {
        let mut g = self.gate.lock().unwrap();
        while *g && !self.stop.load(Ordering::Acquire) {
            g = self.gate_cv.wait(g).unwrap();
        }
    }
}
