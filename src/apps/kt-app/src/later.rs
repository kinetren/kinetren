//! Small files of the program's own written off the UI thread (found-defects 833): the workspace, the
//! recent list, the tour's progress, the start choice, a lesson's copy. A save, an open or a lesson wrote them in its
//! frame, and one write on a busy disk stands for seconds. The newest text of a path replaces one still
//! waiting; `read` answers with what is on its way, so a re-read sees what was just saved. What the
//! person saved (`save`: presets, the last render settings) says when it did not land (`failures`).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

type WriteFn = Box<dyn FnMut(&Path, &str, How) -> std::io::Result<()> + Send>;

/// How a file is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct How {
    /// It must survive a power cut.
    sync: bool,
    /// What lies there did not parse: it is moved aside (`.broken`), not overwritten.
    aside: bool,
    /// A failure is said to the person.
    told: bool,
}

impl How {
    /// A convenience: no fsync (the close waits for it, found-defects 831), a failure costs nothing.
    const SOFT: How = How { sync: false, aside: false, told: false };
    /// The person's own.
    const KEPT: How = How { sync: true, aside: false, told: true };
}

#[derive(Default)]
struct St {
    /// In the order of the first ask.
    queue: Vec<(PathBuf, String, How)>,
    /// What the thread is writing now.
    at: Option<(PathBuf, String, How)>,
    failed: Vec<String>,
    /// What the person saved and did not land: tried once more at the close.
    lost: Vec<(PathBuf, String, How)>,
    /// Files whose unreadable text still lies there: moved aside by the first write that gets to it.
    aside: std::collections::HashSet<PathBuf>,
}

pub(crate) struct Later {
    st: Mutex<St>,
    cv: Condvar,
}

impl Later {
    pub(crate) fn start(mut write: WriteFn) -> Arc<Later> {
        let l = Arc::new(Later { st: Default::default(), cv: Condvar::new() });
        let me = l.clone();
        let _ = std::thread::Builder::new().name("small-files".into()).spawn(move || {
            loop {
                let (path, text, how) = {
                    let mut st = me.st.lock().unwrap_or_else(|e| e.into_inner());
                    st.at = None;
                    me.cv.notify_all();
                    while st.queue.is_empty() {
                        st = me.cv.wait(st).unwrap_or_else(|e| e.into_inner());
                    }
                    let mut d = st.queue.remove(0);
                    d.2.aside |= st.aside.contains(&d.0);
                    st.at = Some(d.clone());
                    d
                };
                let done = write(&path, &text, how);
                {
                    let mut st = me.st.lock().unwrap_or_else(|e| e.into_inner());
                    match done {
                        Ok(()) => {
                            st.aside.remove(&path);
                            st.lost.retain(|l| l.0 != path);
                        }
                        // a newer text of the file stands in the queue: this one is nobody's any more
                        Err(_) if how.told && st.queue.iter().any(|q| q.0 == path) => {}
                        Err(e) if how.told => {
                            st.failed.push(format!("{}: {e}", path.display()));
                            st.lost.push((path, text, how));
                            crate::wake::now();
                        }
                        Err(_) => {}
                    }
                }
                // the live dump names what is not written yet (found-defects 841): the last one draws a frame
                if crate::widgets::field_probe::on() {
                    me.st.lock().unwrap_or_else(|e| e.into_inner()).at = None;
                    crate::wake::now();
                }
            }
        });
        l
    }

    pub(crate) fn push(&self, path: &Path, text: String, how: How) {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        // the newer text of a file that did not land is the one that counts
        st.lost.retain(|l| l.0 != path);
        if how.aside {
            st.aside.insert(path.to_path_buf());
        }
        match st.queue.iter_mut().find(|q| q.0 == path) {
            Some(q) => {
                q.1 = text;
                q.2 = How { sync: q.2.sync || how.sync, aside: q.2.aside || how.aside, told: q.2.told || how.told };
            }
            None => st.queue.push((path.to_path_buf(), text, how)),
        }
        self.cv.notify_all();
    }

    pub(crate) fn pending(&self, path: &Path) -> Option<String> {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let queued = st.queue.iter().find(|q| q.0 == path).map(|q| q.1.clone());
        queued.or_else(|| st.at.as_ref().filter(|a| a.0 == path).map(|a| a.1.clone()))
    }

    pub(crate) fn failures(&self) -> Vec<String> {
        std::mem::take(&mut self.st.lock().unwrap_or_else(|e| e.into_inner()).failed)
    }

    /// Whether something the person saved is not on the disk yet, or did not land.
    pub(crate) fn kept_waiting(&self) -> bool {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        !st.lost.is_empty() || st.queue.iter().chain(&st.at).any(|q| q.2.told)
    }

    /// The close: what did not land is tried once more, and what the person saved is waited for; `false` —
    /// the bound ran out or it did not land again.
    pub(crate) fn flush_kept(&self, bound: Duration) -> bool {
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.failed.clear();
        let again = std::mem::take(&mut st.lost);
        st.queue.extend(again);
        self.cv.notify_all();
        let waits = |s: &mut St| s.queue.iter().chain(&s.at).any(|q| q.2.told);
        let (mut st, _) = self.cv.wait_timeout_while(st, bound, waits).unwrap_or_else(|e| e.into_inner());
        let left: Vec<String> =
            st.queue.iter().chain(&st.at).filter(|q| q.2.told).map(|q| format!("{}: still waiting for the disk", q.0.display())).collect();
        st.failed.extend(left);
        !waits(&mut st) && st.lost.is_empty()
    }

    /// How many files are asked and not written yet.
    pub(crate) fn waiting(&self) -> usize {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        st.queue.len() + usize::from(st.at.is_some())
    }

    /// Wait until what was asked is written, at most `bound`; `false` — it is not.
    pub(crate) fn flush(&self, bound: Duration) -> bool {
        let st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        let waits = |s: &mut St| s.at.is_some() || !s.queue.is_empty();
        let (mut st, _) = self.cv.wait_timeout_while(st, bound, waits).unwrap_or_else(|e| e.into_inner());
        !waits(&mut st)
    }
}

fn the() -> &'static Arc<Later> {
    static L: OnceLock<Arc<Later>> = OnceLock::new();
    L.get_or_init(|| Later::start(Box::new(put)))
}

/// The file itself: tmp + rename, with `sync` by the project's own atomic write.
fn put(path: &Path, text: &str, how: How) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    if how.aside && path.exists() {
        let _ = kt_otio::replace_file(path, &path.with_extension("json.broken"));
    }
    if how.sync {
        return kt_otio::write_atomic(path, text).map(|_| ());
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text)?;
    kt_otio::replace_file(&tmp, path)
}

fn ask(path: &Path, text: String, how: How) -> std::io::Result<()> {
    if cfg!(test) {
        return put(path, &text, how);
    }
    the().push(path, text, how);
    Ok(())
}

/// Write `text` into `path` soon; a test's is in the file at once.
pub(crate) fn write(path: &Path, text: String) {
    let _ = ask(path, text, How::SOFT);
}

/// The same for a record whose file did not parse: it is moved aside first.
pub(crate) fn write_aside(path: &Path, text: String, aside: bool) {
    let _ = ask(path, text, How { aside, ..How::SOFT });
}

/// The same for what the person saved: synced, and a failure is said (`failures`). A test gets it here.
pub(crate) fn save(path: &Path, text: String, aside: bool) -> std::io::Result<()> {
    ask(path, text, How { aside, ..How::KEPT })
}

/// What did not land since it was last asked, in words.
pub(crate) fn failures() -> Vec<String> {
    if cfg!(test) { Vec::new() } else { the().failures() }
}

/// The text of `path`: what is on its way there, else the file's.
pub(crate) fn read(path: &Path) -> std::io::Result<String> {
    let pending = if cfg!(test) { None } else { the().pending(path) };
    pending.map_or_else(|| std::fs::read_to_string(path), Ok)
}

pub(crate) fn kept_waiting() -> bool {
    !cfg!(test) && the().kept_waiting()
}

pub(crate) fn flush_kept(bound: Duration) -> bool {
    cfg!(test) || the().flush_kept(bound)
}

/// What is not written yet, for the live dump.
pub(crate) fn waiting() -> usize {
    if cfg!(test) { 0 } else { the().waiting() }
}

/// `path` is there, or on its way.
pub(crate) fn exists(path: &Path) -> bool {
    (!cfg!(test) && the().pending(path).is_some()) || path.exists()
}

pub(crate) fn flush(bound: Duration) -> bool {
    cfg!(test) || the().flush(bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Test 3728 (found-defects 833): a small file is asked for while the disk answers nothing; a read
    /// meanwhile sees the text on its way, a newer text replaces one still waiting, and the end waits no
    /// longer than its bound.
    #[test]
    fn t3728_a_small_file_waits_for_no_disk() {
        let disk = Arc::new((Mutex::new(false), Condvar::new()));
        let wrote = Arc::new(Mutex::new(Vec::<(PathBuf, String, How)>::new()));
        let l = {
            let (disk, wrote) = (disk.clone(), wrote.clone());
            Later::start(Box::new(move |p, t, how| {
                let mut free = disk.0.lock().unwrap();
                while !*free {
                    free = disk.1.wait(free).unwrap();
                }
                wrote.lock().unwrap().push((p.to_path_buf(), t.to_string(), how));
                if p == Path::new("c.json") { Err(std::io::Error::other("the disk is full")) } else { Ok(()) }
            }))
        };
        let (a, b) = (Path::new("a.json"), Path::new("b.json"));
        l.push(b, "b0".into(), How::SOFT);
        // the thread holds `b0` in its hands: what follows waits in the queue
        let deadline = kt_time::test_deadline();
        while l.st.lock().unwrap().at.is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        l.push(a, "a1".into(), How::KEPT);
        l.push(a, "a2".into(), How::SOFT);
        l.push(Path::new("c.json"), "c".into(), How::KEPT);
        assert_eq!(l.pending(a).as_deref(), Some("a2"));
        assert_eq!(l.pending(b).as_deref(), Some("b0"), "the one being written is read too");
        assert_eq!(l.waiting(), 3, "the one being written and the two that wait");
        assert!(!l.flush(Duration::ZERO) && wrote.lock().unwrap().is_empty());
        *disk.0.lock().unwrap() = true;
        disk.1.notify_all();
        assert!(l.flush(kt_time::TEST_WAIT));
        let want = vec![
            (b.to_path_buf(), "b0".to_string(), How::SOFT),
            (a.to_path_buf(), "a2".to_string(), How::KEPT),
            (PathBuf::from("c.json"), "c".to_string(), How::KEPT),
        ];
        assert_eq!(*wrote.lock().unwrap(), want, "the newest text");
        assert_eq!((l.pending(a), l.waiting()), (None, 0));
        assert_eq!(l.failures(), vec!["c.json: the disk is full".to_string()], "what the person saved and did not land is said");
        assert!(l.failures().is_empty(), "once");
        // the close: it is tried once more, the rest of the person's is waited for, and what did not land is named
        assert!(l.kept_waiting(), "what did not land is not forgotten");
        wrote.lock().unwrap().clear();
        assert!(!l.flush_kept(kt_time::TEST_WAIT), "it did not land again");
        assert_eq!(wrote.lock().unwrap().len(), 1, "only what did not land is written again");
        assert_eq!(l.failures().len(), 1);
        *disk.0.lock().unwrap() = false;
        l.push(a, "a3".into(), How::KEPT);
        assert!(!l.flush_kept(Duration::ZERO));
        assert!(l.failures().iter().any(|f| f.contains("a.json")), "what the bound left behind is named");
        *disk.0.lock().unwrap() = true;
        disk.1.notify_all();
        assert!(l.flush(kt_time::TEST_WAIT));
    }

    /// Test 3743 (review of ui-disk-calls): a write that failed after a newer text of its file was asked is
    /// nobody's: nothing is said of it, the close does not write it over the newer one.
    #[test]
    fn t3743_a_failed_write_is_not_tried_over_a_newer_text() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let wrote = Arc::new(Mutex::new(Vec::<String>::new()));
        let l = {
            let (gate, wrote) = (gate.clone(), wrote.clone());
            Later::start(Box::new(move |_, t, _| {
                let mut free = gate.0.lock().unwrap();
                while !*free {
                    free = gate.1.wait(free).unwrap();
                }
                wrote.lock().unwrap().push(t.to_string());
                if t == "A" { Err(std::io::Error::other("full")) } else { Ok(()) }
            }))
        };
        let p = Path::new("p.json");
        l.push(p, "A".into(), How::KEPT);
        let deadline = kt_time::test_deadline();
        while l.st.lock().unwrap().at.is_none() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        l.push(p, "B".into(), How::KEPT);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        assert!(l.flush(kt_time::TEST_WAIT));
        assert!(!l.kept_waiting() && l.failures().is_empty(), "a file that is saved is said not to be");
        assert!(l.flush_kept(kt_time::TEST_WAIT));
        assert_eq!(wrote.lock().unwrap().last().map(String::as_str), Some("B"), "the older text was written over the newer");
    }

    /// Test 3741 (review of ui-disk-calls): an unreadable file is moved aside by the first write that gets to
    /// it, not by the first that was asked: a write that failed before it leaves the next one to do it.
    #[test]
    fn t3741_an_unreadable_file_is_moved_aside_by_the_write_that_lands() {
        let hows = Arc::new(Mutex::new(Vec::new()));
        let l = {
            let hows = hows.clone();
            Later::start(Box::new(move |_, _, how| {
                let mut h = hows.lock().unwrap();
                h.push(how.aside);
                if h.len() == 1 { Err(std::io::Error::other("no folder")) } else { Ok(()) }
            }))
        };
        for (text, aside) in [("1", true), ("2", false), ("3", false)] {
            l.push(Path::new("p.json"), text.into(), How { aside, ..How::KEPT });
            assert!(l.flush(kt_time::TEST_WAIT));
        }
        assert_eq!(*hows.lock().unwrap(), [true, true, false]);
    }
}
