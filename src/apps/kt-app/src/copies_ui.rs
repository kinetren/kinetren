//! The persistent cache of the preview, on the interface's side (persistent-cache, rows A10, B1, D1): the
//! switch beside the preview quality, the copy's mark on a bin card, "Use a camera's copy…", and the two
//! rows of the Diagnostics window. The folders themselves are the Preferences' (`cache_prefs`).

use crate::app::KtApp;
use crate::i18n::{k, tr};
use crate::render_dialog::size_text;
use eframe::egui;
use kt_engine::copies::{Card, Config};
use kt_media::cache_folder::{Folder, Tenant};
use kt_media::copy::{self, CopyMaker, CopyMode, Mismatch};
use kt_model::MediaId;
use std::path::PathBuf;
use std::sync::Arc;

/// Every step the preview offers (1/2 … 1/16), as the preview's own list (H14: no gap a person would look for).
const MODES: [CopyMode; 6] =
    [CopyMode::AsPreview, CopyMode::Half, CopyMode::Quarter, CopyMode::Eighth, CopyMode::Sixteenth, CopyMode::Off];

/// The mode as the start record keeps it.
fn code(m: CopyMode) -> &'static str {
    match m {
        CopyMode::AsPreview => "preview",
        CopyMode::Half => "half",
        CopyMode::Quarter => "quarter",
        CopyMode::Eighth => "eighth",
        CopyMode::Sixteenth => "sixteenth",
        CopyMode::Off => "off",
    }
}

fn mode_name(m: CopyMode) -> &'static str {
    match m {
        CopyMode::AsPreview => tr(k::pcache::AS_PREVIEW),
        CopyMode::Half => "1/2",
        CopyMode::Quarter => "1/4",
        CopyMode::Eighth => "1/8",
        CopyMode::Sixteenth => "1/16",
        CopyMode::Off => tr(k::pcache::OFF),
    }
}

/// The name the switch itself shows: as short as the preview quality's beside it (H14: "As in the preview" made the
/// switch far too long; the list and the hint keep the full name).
fn mode_short(m: CopyMode) -> &'static str {
    match m {
        CopyMode::AsPreview => tr(k::pcache::AS_PREVIEW_SHORT),
        m => mode_name(m),
    }
}

/// What a kind of the store holds and did in this process.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Figures {
    pub bytes: u64,
    pub reads: u64,
    pub writes: u64,
}

enum Bound {
    Yes,
    No(Mismatch),
    Failed(String),
}

#[derive(Default)]
pub struct CopiesUi {
    /// The marks as laid out for the cards' state (`Copies::stamp`).
    marks: std::collections::HashMap<MediaId, (Card, Arc<egui::Galley>)>,
    marks_at: Option<u64>,
    /// A camera's copy being checked: the card it is for.
    binding: Option<(MediaId, kt_time::sched::Answer<Bound>)>,
    /// Frames and copies, as last sampled for the Diagnostics window.
    pub figures: [Figures; 2],
    /// The frames tier's state as the switch shows it (cache-graphs D3), made when its key moves.
    pub state: TierState,
}

/// What the Persistent cache switch says after its value (cache-graphs D3): kept, writing (with the processor encoder
/// named), writes nothing, off; the folder and the encoder in its hover; an icon alone in a narrow row.
#[derive(Clone, Default)]
pub struct TierState {
    key: Option<(CopyMode, bool, bool, u64, u64)>,
    pub text: String,
    pub icon: &'static str,
    pub hover: String,
    /// The text's width as laid out when it was made: a row narrower than it shows the icon.
    width: f32,
}

/// An encoder of the processor, not a card's: the cascade's own flag (`EncoderSpec::hardware`), and `mpeg4`, the
/// segment writer's last resort outside the H.264 cascade, which every libavcodec has (disk-cache-during-play D2).
pub(crate) fn processor_encoder(name: &str) -> bool {
    let cascade = kt_ffmpeg::encoders::codec_candidates(kt_ffmpeg::search::Os::NATIVE, kt_ffmpeg::format::VideoCodec::H264);
    match cascade.iter().find(|e| e.name == name) {
        Some(e) => !e.hardware,
        None => name == "mpeg4",
    }
}

impl KtApp {
    /// Which copies the preview plays from: the person's choice, kept between projects.
    pub(crate) fn cache_mode(&self) -> CopyMode {
        let kept = self.start.store.start.persistent_cache.as_deref();
        MODES.into_iter().find(|m| Some(code(*m)) == kept).unwrap_or_default()
    }

    /// Keep the preview's frames, the copies of heavy sources and the wand's paths in the project's cache folder, as
    /// the switch says. "Off" reads and writes neither (the wand's paths stay in memory); a copy that plays gives its
    /// place to the original.
    pub(crate) fn set_persistent_cache(&self) {
        let mode = self.cache_mode();
        let root = self.cache_folder();
        let frames = root.clone().filter(|_| mode != CopyMode::Off);
        self.player.set_render_cache(frames.map(|root| kt_engine::render_cache::Config {
            codec: Arc::new(kt_media::segment::ffmpeg::FfmpegSegments::from_env()),
            root,
            made: kt_engine::render_cache::Made::of(kt_media::ffmpeg::backend_info().map_or(0, |b| b.avcodec_version.0)),
            cap: kt_engine::render_cache::cap_from_env(),
        }));
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(PathBuf::from));
        // the wand's follow (wand-follow 3.0): its own sources through the project's index, its paths kept in the
        // folder unless the switch is Off (then in memory only); the following itself does not depend on the switch
        let (index, wand_base) = (root.clone(), base.clone());
        self.player.wand_follow().set_config(Some(kt_engine::wand_follow::Config {
            open: Arc::new(move |p| {
                let p = crate::util::resolve_media_path(wand_base.as_deref(), p);
                crate::util::open_source_indexed(&p, index.as_deref()).ok()
            }),
            root: root.clone().filter(|_| mode != CopyMode::Off),
            // a composition's picture is composed for the pass on the offline device's sibling (wand-follow D9.1): asked by the pass
            // when a composition's span is first to be laid, never at a start
            executor: Some(Arc::new(kt_gpu::wand_engine)),
        }));
        self.player.render_cache().set_notify(crate::wake::soon);
        let copies = self.player.copies();
        copies.set_mode(mode);
        copies.set_notify(crate::wake::soon);
        copies.set_config(root.map(|root| Config {
            maker: Arc::new(copy::ffmpeg::FfmpegCopies::from_env()),
            root,
            resolve: Arc::new(move |p| {
                let p = PathBuf::from(crate::util::resolve_media_path(base.as_deref(), p));
                p.is_file().then_some(p)
            }),
        }));
    }

    /// The tier's state for the switch, made again only when what it says may have changed (atomics per frame; the
    /// folder's sizes and the strings only then).
    fn tier_state(&mut self, ui: &egui::Ui) {
        let rc = self.player.render_cache();
        let mode = self.cache_mode();
        let key = (mode, rc.is_on(), rc.writing(), rc.counts().0, rc.said_gen());
        if self.copies_ui.state.key == Some(key) {
            return;
        }
        let folder = self.cache_folder().and_then(|r| Folder::peek(&r));
        let kept = folder.as_ref().and_then(|f| f.known_sizes().get(&Tenant::Frames).map(|v| v.0)).unwrap_or(0);
        let place = self.cache_folder().map(|p| p.display().to_string()).unwrap_or_default();
        let (text, icon, encoder) = match rc.status() {
            // the switch's own value says Off, and a tier not running (no project folder yet) has nothing to say beside
            // "Auto": no state at all (spec-features' B1, checklist 33 — never a word the person already sees, never a
            // contradiction of it)
            _ if mode == CopyMode::Off => (String::new(), "", String::new()),
            None => (String::new(), "", String::new()),
            Some(Err(why)) => (tr(k::pcache::STATE_NOTHING).to_string(), crate::icons::WARN, why),
            Some(Ok(enc)) if rc.writing() && processor_encoder(&enc) => {
                (tr(k::pcache::STATE_WRITING_CPU).to_string(), crate::icons::SAVE, enc)
            }
            Some(Ok(enc)) if rc.writing() => (tr(k::pcache::STATE_WRITING).to_string(), crate::icons::SAVE, enc),
            Some(Ok(enc)) => (crate::tf!(k::pcache::STATE_KEPT, kept >> 20), crate::icons::CHECK, enc),
        };
        let encoder = if encoder.is_empty() { tr(k::pcache::STATE_NO_ENCODER_YET).to_string() } else { encoder };
        let hover = crate::tf!(k::pcache::STATE_HOVER, &text, place, encoder);
        let font = egui::TextStyle::Body.resolve(ui.style());
        let width = ui.fonts_mut(|f| f.layout_no_wrap(text.clone(), font, egui::Color32::WHITE).size().x);
        self.copies_ui.state = TierState { key: Some(key), text, icon, hover, width };
    }

    /// The switch beside the preview quality.
    pub(crate) fn draw_cache_switch(&mut self, ui: &mut egui::Ui) {
        let was = self.cache_mode();
        let mut mode = was;
        // the disk and the value, at every width of the window (t790); the hint and the list say the name
        let text = format!("{} {}", crate::icons::DISK, mode_short(mode));
        let shown = egui::ComboBox::from_id_salt("persistent_cache").selected_text(text).show_ui(ui, |ui| {
            ui.weak(tr(k::pcache::TITLE));
            for m in MODES {
                let r = ui.selectable_value(&mut mode, m, mode_name(m));
                crate::widgets::field_probe::note(
                    match m {
                        CopyMode::AsPreview => "pcache.preview",
                        CopyMode::Half => "pcache.half",
                        CopyMode::Quarter => "pcache.quarter",
                        CopyMode::Eighth => "pcache.eighth",
                        CopyMode::Sixteenth => "pcache.sixteenth",
                        CopyMode::Off => "pcache.off",
                    },
                    r.rect,
                );
            }
        });
        crate::widgets::field_probe::note("pcache.switch", shown.response.rect);
        self.hint(shown.response, tr(k::pcache::HINT));
        // the tier's state after the value (D3): its words where the row has room, its icon where it has not, never a
        // longer control (the owner's з4); the folder and the encoder in its hover
        self.tier_state(ui);
        let st = &self.copies_ui.state;
        let narrow = ui.available_width() < st.width + 12.0;
        let shown_text = if narrow { st.icon } else { st.text.as_str() };
        if !shown_text.is_empty() {
            let r = ui.add(egui::Label::new(egui::RichText::new(shown_text).weak()).sense(egui::Sense::hover()));
            crate::widgets::field_probe::note("pcache.state", r.rect);
            if r.hovered() {
                let hover = self.copies_ui.state.hover.clone();
                self.hint(r, &hover);
            }
        }
        if mode != was {
            self.start.store.set_persistent_cache(code(mode));
            crate::tele_journal::record(crate::tele_journal::Kind::Act, &format!("persistent cache: {}", code(mode)));
            // the harness sets a store of its own: its "Off" drops it
            if cfg!(test) {
                self.player.copies().set_mode(mode);
                if mode == CopyMode::Off {
                    self.player.set_render_cache(None);
                }
            } else {
                self.set_persistent_cache();
            }
        }
    }

    /// The mark of a card's copy, in its corner; the text a hover adds.
    pub(crate) fn draw_copy_mark(&mut self, p: &egui::Painter, thumb: egui::Rect, id: MediaId) {
        let copies = self.player.copies();
        let at = copies.stamp();
        if self.copies_ui.marks_at != Some(at) {
            self.copies_ui.marks_at = Some(at);
            self.copies_ui.marks.clear();
            for m in self.model.doc().media.iter() {
                let Some(c) = copies.card(m.id) else { continue };
                let text = match &c {
                    Card::Making(a, b) => format!("{} {} %", crate::icons::DISK, a * 100 / (*b).max(1)),
                    Card::Copy(_, h) => format!("{} {h}", crate::icons::DISK),
                    Card::Camera => format!("{} {}", crate::icons::DISK, crate::icons::CAMERA),
                    Card::Failed(_) => format!("{} {}", crate::icons::DISK, crate::icons::WARN),
                };
                let g = p.layout_no_wrap(text, egui::FontId::proportional(11.0), egui::Color32::from_gray(230));
                self.copies_ui.marks.insert(m.id, (c, g));
            }
        }
        let Some((_, g)) = self.copies_ui.marks.get(&id) else { return };
        let at = thumb.right_top() + egui::vec2(-4.0 - g.size().x, 2.0);
        let back = egui::Rect::from_min_size(at, g.size()).expand2(egui::vec2(3.0, 1.0));
        p.rect_filled(back, 2.0, egui::Color32::from_black_alpha(170));
        p.galley(at, g.clone(), egui::Color32::from_gray(230));
        crate::widgets::field_probe::note("bin.copy", back);
    }

    /// What the card's hint says of its copy.
    pub(crate) fn copy_hint(&self, id: MediaId) -> Option<String> {
        Some(match &self.copies_ui.marks.get(&id)?.0 {
            Card::Making(a, b) => crate::tf!(k::pcache::MAKING, a, b),
            Card::Copy(w, h) => crate::tf!(k::pcache::COPY, w, h),
            Card::Camera => tr(k::pcache::CAMERA).to_string(),
            Card::Failed(why) => crate::tf!(k::pcache::FAILED, why),
        })
    }

    /// The card's items: a camera's own copy in place of one of ours, and back.
    pub(crate) fn copy_menu(&mut self, ui: &mut egui::Ui, id: MediaId) {
        let camera = matches!(self.copies_ui.marks.get(&id), Some((Card::Camera, _)));
        let r = ui.button(tr(k::pcache::USE_CAMERA));
        crate::widgets::field_probe::note("bin.copy.camera", r.rect);
        if self.hint(r, tr(k::pcache::USE_CAMERA_HINT)).clicked() {
            ui.close();
            if let Some(p) = crate::app::pick_file(tr(k::pcache::USE_CAMERA), "Video", &["mp4", "mov", "lrv", "lrf", "mxf", "mkv"]) {
                self.bind_camera(id, Some(p));
            }
        }
        if camera && ui.button(tr(k::pcache::DROP_CAMERA)).clicked() {
            ui.close();
            self.bind_camera(id, None);
        }
    }

    /// Check and bind a camera's copy on the media lane (`None` — unbind): both files are read whole.
    pub(crate) fn bind_camera(&mut self, id: MediaId, camera: Option<PathBuf>) {
        let Some(root) = self.cache_folder() else { return };
        let base = self.project_path.as_deref().and_then(|p| p.parent().map(PathBuf::from));
        let Some(path) = self.model.doc().file(id).map(|m| m.path.clone()) else { return };
        let path = PathBuf::from(crate::util::resolve_media_path(base.as_deref(), &path));
        let (answer, reply) = kt_time::sched::Answer::new();
        crate::app::media_lane().post(move |_| {
            let maker = copy::ffmpeg::FfmpegCopies::from_env();
            let done = (|| {
                let folder = Folder::open(&root).map_err(|e| Bound::Failed(e.to_string()))?;
                let f = maker.facts(&folder, &path).ok_or_else(|| Bound::Failed(path.display().to_string()))?;
                match &camera {
                    Some(c) => {
                        maker.check_camera(&path, c).map_err(Bound::No)?;
                        copy::bind_camera(&folder, f.id, c).map_err(|e| Bound::Failed(e.to_string()))
                    }
                    None => {
                        copy::unbind_camera(&folder, f.id);
                        Ok(())
                    }
                }
            })();
            reply.send(done.err().unwrap_or(Bound::Yes));
            crate::wake::now();
        });
        self.copies_ui.binding = Some((id, answer));
    }

    /// A camera's copy that was checked: it plays, or the card says what differs.
    pub(crate) fn take_camera(&mut self) {
        let grace = std::time::Duration::ZERO;
        let Some(done) = self.copies_ui.binding.as_ref().and_then(|(_, a)| a.take_within(grace)) else { return };
        self.copies_ui.binding = None;
        let secs = |v: f64| format!("{v:.2}");
        match done {
            Bound::Yes => self.player.copies().look_again(),
            Bound::No(Mismatch::Duration(a, b)) => self.refuse(crate::tf!(k::pcache::DIFFERS_DURATION, secs(a), secs(b))),
            Bound::No(Mismatch::Frames(a, b)) => self.refuse(crate::tf!(k::pcache::DIFFERS_FRAMES, a, b)),
            Bound::No(Mismatch::Audio(a, b)) => self.refuse(crate::tf!(k::pcache::DIFFERS_SOUND, secs(a), secs(b))),
            Bound::No(Mismatch::Unreadable(why)) | Bound::Failed(why) => self.refuse(crate::tf!(k::pcache::UNREADABLE, why)),
        }
    }

    /// The store's two kinds, sampled with the other figures of the Diagnostics window: what was last
    /// counted, the disk is not touched.
    pub(crate) fn sample_copies(&mut self) {
        let folder = self.cache_folder().and_then(|r| Folder::peek(&r));
        let sizes = folder.as_ref().map(|f| f.known_sizes()).unwrap_or_default();
        let bytes = |t| sizes.get(&t).map_or(0, |v| v.0);
        let (writes, reads) = self.player.render_cache().counts();
        self.copies_ui.figures = [
            Figures { bytes: bytes(Tenant::Frames), reads, writes },
            Figures {
                bytes: bytes(Tenant::Copy),
                reads: folder.as_ref().map_or(0, |f| f.counts(Tenant::Copy).0),
                writes: self.player.copies().made(),
            },
        ];
    }

    /// The disk graph's line (cache-graphs D2): what each tier holds against the folder's cap, what the cycle dropped in
    /// this process, what the frames tier does now, and the folder's MB/s read and written this second. Made at the graph's sample, never per frame.
    pub(crate) fn disk_cache_text(&self, (read, written): (f32, f32)) -> String {
        let folder = self.cache_folder().and_then(|r| Folder::peek(&r));
        let sizes = folder.as_ref().map(|f| f.known_sizes()).unwrap_or_default();
        let mb = |b: u64| format!("{}", b >> 20);
        let held = |t| mb(sizes.get(&t).map_or(0, |v| v.0));
        let cap = folder.as_ref().map_or(String::from("—"), |f| mb(f.cap()));
        let drops: u64 = folder.as_ref().map_or(0, |f| [Tenant::Frames, Tenant::Mix, Tenant::Copy].iter().map(|t| f.counts(*t).2).sum());
        let rc = self.player.render_cache();
        let state = match rc.status() {
            None => tr(k::perf::DISK_OFF).to_string(),
            Some(Err(why)) => crate::tf!(k::perf::DISK_NO_ENCODER, why),
            Some(Ok(enc)) if rc.writing() => crate::tf!(k::perf::DISK_WRITING, enc),
            Some(Ok(_)) => tr(k::perf::DISK_IDLE).to_string(),
        };
        let io = crate::tf!(k::perf::DISK_IO, format!("{read:.1}"), format!("{written:.1}"));
        crate::tf!(k::perf::DISK_TEXT, held(Tenant::Frames), held(Tenant::Mix), held(Tenant::Copy), cap, drops, state, io)
    }

    /// The persistent cache in the Diagnostics window: the two kinds the store has, in one row, with a
    /// store to speak of; under it, why it writes nothing when it does not.
    pub(crate) fn draw_cache_figures(&mut self, ui: &mut egui::Ui) {
        let status = self.player.render_cache().status();
        let [frames, copies] = self.copies_ui.figures;
        if status.is_none() && self.copies_ui.figures == [Figures::default(); 2] {
            return;
        }
        // the writer has a segment open: the frames row says so at its end, so no row comes and goes while a play
        // writes (disk-cache-during-play D5)
        let writing = match &status {
            Some(Ok(enc)) if self.player.render_cache().writing() => Some(enc.clone()),
            _ => None,
        };
        let mut shown = Vec::with_capacity(2);
        ui.columns(2, |cols| {
            for (c, (key, f, probe)) in [(k::pcache::FRAMES, frames, "diag.pcache.frames"), (k::pcache::COPIES, copies, "diag.pcache.copies")].into_iter().enumerate() {
                cols[c].style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                let mut text = crate::tf!(key, size_text(f.bytes), f.reads, f.writes);
                if let (0, Some(enc)) = (c, &writing) {
                    text.push(' ');
                    text.push_str(&crate::tf!(k::pcache::WRITING, enc));
                }
                let r = cols[c].weak(text);
                crate::widgets::field_probe::note(probe, r.rect);
                if c == 0 && writing.is_some() {
                    crate::widgets::field_probe::note("diag.pcache.writing", r.rect);
                }
                shown.push(r);
            }
        });
        let on = match &status {
            Some(Ok(enc)) if !enc.is_empty() => format!(" {}", crate::tf!(k::perf::RENDER_CACHE_ON, enc)),
            _ => String::new(),
        };
        // the half column cuts the row's ending short: its hint says it whole
        let writes = writing.as_ref().map_or(String::new(), |enc| format!(" {}", crate::tf!(k::pcache::WRITING, enc)));
        for (c, r) in shown.into_iter().enumerate() {
            let tail = if c == 0 { writes.as_str() } else { "" };
            self.hint(r, &format!("{}: {}.{on}{tail}", tr(k::pcache::TITLE), mode_name(self.cache_mode())));
        }
        if let Some(Err(why)) = status {
            ui.weak(crate::tf!(k::perf::RENDER_CACHE_OFF, why));
        }
    }
}
