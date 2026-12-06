//! t4304 (fx-graph-outputs D1; capability `plugins`): a kind's extra outputs are declared, and a declaration that
//! cannot be honoured is refused at registration, by name — a picture or a matte output on a sound kind, a sound
//! output on a picture kind, more than `MAX_OUTPUTS`, a picture kind's output with no barrier graph to give it (D2:
//! a picture output is a pass of that graph; the built-in greenscreen's matte registers with its graph checked
//! giving it).

use std::sync::Arc;

use kt_plugin_api::{
    Decl, Gpu, MAX_OUTPUTS, Manifest, Media, OutputDecl, OutputKind, ParamKind, ParamSpec, ParamUnit, Plugin, Registry,
    VideoClass,
};

struct P(Manifest);

impl Plugin for P {
    fn manifest(&self) -> &Manifest {
        &self.0
    }
}

fn plugin(id: &'static str, media: Media, decl: Decl) -> Arc<dyn Plugin> {
    Arc::new(P(Manifest {
        id: id.into(),
        media,
        passport: vec![ParamSpec::num("x", 0.0, 1.0, 0.5, 0.01, ParamUnit::None, ParamKind::Smooth)],
        rows: Vec::new(),
        decl,
        ui: Default::default(),
    }))
}

const fn out(kind: OutputKind) -> OutputDecl {
    OutputDecl { name_key: "fxout.x", kind }
}

const NINE: [OutputDecl; 9] = [out(OutputKind::Sound); 9];
const SOUND_TWO: [OutputDecl; 2] = [out(OutputKind::Sound); 2];
const PICTURE: [OutputDecl; 1] = [out(OutputKind::Picture)];
const MATTE: [OutputDecl; 1] = [out(OutputKind::Matte)];
const SOUND: [OutputDecl; 1] = [out(OutputKind::Sound)];

fn tap(id: &str) -> &'static str {
    Box::leak(format!("fn tap_{id}(c: vec4<f32>) -> vec4<f32> {{ return c; }}").into_boxed_str())
}

#[test]
fn t4304_outputs_are_declared_and_checked() {
    let mut reg = Registry::new();
    let sound = |outputs: &'static [OutputDecl]| Decl { state: true, outputs, ..Decl::default() };
    let picture = |id: &str, outputs: &'static [OutputDecl]| Decl {
        video_class: Some(VideoClass::PointWise),
        gpu: Gpu::Wgsl(tap(id)),
        outputs,
        ..Decl::default()
    };
    let refused = [
        (plugin("s_picture", Media::AudioFx, sound(&PICTURE)), "a picture output on a sound kind"),
        (plugin("s_matte", Media::AudioFx, sound(&MATTE)), "a matte output on a sound kind"),
        (plugin("s_nine", Media::AudioFx, sound(&NINE)), "more outputs than a node gives"),
        (plugin("p_sound", Media::VideoFx, picture("p_sound", &SOUND)), "a sound output on a picture kind"),
        (plugin("p_matte", Media::VideoFx, picture("p_matte", &MATTE)), "a picture output on a kind with no barrier graph"),
    ];
    assert_eq!(NINE.len(), MAX_OUTPUTS + 1);
    for (p, why) in refused {
        let id = p.manifest().id.to_string();
        match reg.register(p) {
            Err(r) => assert!(r.reason.contains(why), "{id}: refused for another reason: {}", r.reason),
            Ok(()) => panic!("{id}: registered with {why}"),
        }
    }
    reg.register(plugin("s_bands", Media::AudioFx, sound(&SOUND_TWO))).expect("a sound kind with two sound outputs");
    reg.register(plugin("p_none", Media::VideoFx, picture("p_none", &[]))).expect("a kind with no extra output");
}
