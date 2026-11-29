//! Disk calls a gesture asks for, off the UI thread (ui-disk-calls, found-defects 840, 911, 1002): the job runs
//! on a lane of its own, and what it answers lands within the frame when the disk is quick, in a later
//! frame when it is not. A window that asked the disk in its frame stood with it.
//!
//! The guard is t3730: a disk call in kt-app stands in its list with the reason it is not on the UI
//! thread, or in a job given here.

use crate::app::{KtApp, media_grace};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

type Land = Box<dyn FnOnce(&mut KtApp) + Send>;

/// Whose an answer is: what becomes of it when another project is opened and at the close.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Whose {
    /// A question of the project shown (its sources, its render's file): nobody's when it goes.
    Project,
    /// A question of the program (its FFmpeg, the recent list): it goes on over another project.
    Program,
    /// What the person asked to be written or removed: it goes on, and the close waits for it.
    Write,
}

/// An answer on its way: `Some` — it came; `None` with the flag — it never will.
pub(crate) struct DiskAsk {
    pub(crate) whose: Whose,
    take: Box<dyn FnMut(Duration) -> Option<Land> + Send>,
    gone: Box<dyn Fn() -> bool + Send>,
}

/// Three lanes, each in order. The program's own files; the person's paths that are only asked about (a
/// share that stands holds its own questions alone); what the person writes.
pub(crate) fn lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("ui-disk", kt_time::sched::Class::Answer))
}

pub(crate) fn ask_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("ui-ask", kt_time::sched::Class::Answer))
}

pub(crate) fn write_lane() -> &'static kt_time::sched::LaneRef {
    static L: std::sync::OnceLock<kt_time::sched::LaneRef> = std::sync::OnceLock::new();
    L.get_or_init(|| kt_time::sched::Lane::open("ui-write", kt_time::sched::Class::Answer))
}

/// How often each recovery file was written, and the turn of its removal: the removal of one is asked on
/// the UI thread and runs later, and a newer state may be written there meanwhile, by this project's app or
/// the next one's.
struct Written {
    times: AtomicU64,
    turn: Mutex<()>,
}

fn written_of(path: &Path) -> Arc<Written> {
    static W: OnceLock<Mutex<HashMap<PathBuf, Arc<Written>>>> = OnceLock::new();
    let mut w = W.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    w.entry(path.to_path_buf()).or_insert_with(|| Arc::new(Written { times: AtomicU64::new(0), turn: Mutex::new(()) })).clone()
}

/// `path` is written from here on.
pub(crate) fn written(path: &Path) {
    let w = written_of(path);
    let _turn = w.turn.lock().unwrap_or_else(|e| e.into_inner());
    w.times.fetch_add(1, Ordering::AcqRel);
}

impl KtApp {
    /// Ask about the project shown, of the person's paths.
    pub(crate) fn disk_project<T: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut KtApp, T) + Send + 'static,
    ) {
        self.disk_on(ask_lane(), Whose::Project, job, land);
    }

    /// Ask about the program's own files.
    pub(crate) fn disk_program<T: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut KtApp, T) + Send + 'static,
    ) {
        self.disk_on(lane(), Whose::Program, job, land);
    }

    /// Ask about paths of the person's that are not the project's.
    pub(crate) fn disk_paths<T: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut KtApp, T) + Send + 'static,
    ) {
        self.disk_on(ask_lane(), Whose::Program, job, land);
    }

    /// Write or remove what the person asked for.
    pub(crate) fn disk_write<T: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut KtApp, T) + Send + 'static,
    ) {
        self.disk_on(write_lane(), Whose::Write, job, land);
    }

    /// Run `job` on `lane`; `land` gets its answer on the UI thread.
    fn disk_on<T: Send + 'static>(
        &mut self,
        lane: &'static kt_time::sched::LaneRef,
        whose: Whose,
        job: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&mut KtApp, T) + Send + 'static,
    ) {
        let (answer, reply) = kt_time::sched::Answer::new();
        lane.post(move |_| {
            reply.send(job());
            crate::wake::now();
        });
        let answer = Arc::new(answer);
        let (gone, mut land) = (answer.clone(), Some(land));
        self.disk_asks.push(DiskAsk {
            whose,
            take: Box::new(move |grace| {
                let t = answer.take_within(grace)?;
                let land = land.take()?;
                Some(Box::new(move |app: &mut KtApp| land(app, t)) as Land)
            }),
            gone: Box::new(move || gone.abandoned()),
        });
        self.take_disk(media_grace());
    }

    /// The answers that came within `grace`, landed: one deadline for them all.
    pub(crate) fn take_disk(&mut self, grace: Duration) {
        if self.disk_asks.is_empty() {
            return;
        }
        let until = std::time::Instant::now() + grace;
        let mut left = Vec::new();
        for mut ask in std::mem::take(&mut self.disk_asks) {
            match (ask.take)(until.saturating_duration_since(std::time::Instant::now())) {
                Some(land) => land(self),
                None if (ask.gone)() => {}
                None => left.push(ask),
            }
        }
        left.append(&mut self.disk_asks);
        self.disk_asks = left;
    }

    /// The close: what the person asked to be written, until the close's moment; a question is dropped.
    pub(crate) fn close_disk(&mut self, until: std::time::Instant) {
        self.disk_asks.retain(|a| a.whose == Whose::Write);
        if self.disk_asks.is_empty() {
            return;
        }
        let since = std::time::Instant::now();
        self.take_disk(until.saturating_duration_since(since));
        kt_time::shutdown::record("disk", since, self.disk_asks.is_empty());
    }

    /// Show a folder or a file in the system's file manager (`make`: a folder of ours, created when it is
    /// not there); a failure is said.
    pub(crate) fn open_outside(&mut self, path: &Path, make: bool) {
        let p = path.to_path_buf();
        self.disk_paths(
            move || {
                if make {
                    let _ = std::fs::create_dir_all(&p);
                }
                crate::util::open_in_file_manager(&p)
            },
            |app, done| {
                if let Err(e) = done {
                    app.warn(e);
                }
            },
        );
    }

    /// Remove a recovery file: not one written anew while the removal waited for the disk, by this
    /// project's app or the one that came after it.
    pub(crate) fn remove_recovery(&mut self, path: PathBuf) {
        let w = written_of(&path);
        let seen = w.times.load(Ordering::Acquire);
        self.disk_on(
            lane(),
            Whose::Write,
            move || {
                let _turn = w.turn.lock().unwrap_or_else(|e| e.into_inner());
                if w.times.load(Ordering::Acquire) == seen {
                    let _ = std::fs::remove_file(&path);
                }
            },
            |_, ()| {},
        );
    }

    /// What the person saved and did not land (`later::failures`), said.
    pub(crate) fn poll_small_files(&mut self) {
        for e in crate::later::failures() {
            self.warn(crate::tf!(crate::i18n::k::msg::FILE_NOT_WRITTEN, e));
        }
    }
}
