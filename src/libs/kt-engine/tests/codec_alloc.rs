//! t2317 (local-cost-queue, row 314; capability `plugins`): a frame of the shared audio codec
//! allocates nothing but its packet's payload, once — the transforms' scratch is on the stack, the
//! predictors update without copying the prediction — and the decoded samples repeat their bytes and stay within SIGNAL
//! (a quantiser decides) of the stored references `t2317_predict_<bool>` (determinism-relaxed D5; stored from the tree
//! whose digests were printed before local-cost-queue, 87f6f38d). It lives in kt-engine for the test kit's classes.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use kt_plugin_api::audio_codec::{Damage, Decoder, Encoder, N};
use kt_plugin_api::math::FrozenMath;

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

fn allocs() -> u64 {
    ALLOCS.with(|c| c.get())
}

/// Music-like material: two tones, a sweep and a click every 0.3 s.
fn signal(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let t = i as f64 / 48_000.0;
            0.3 * (t * 440.0 * std::f64::consts::TAU).fsin()
                + 0.2 * (t * (200.0 + 900.0 * t) * std::f64::consts::TAU).fsin()
                + if i % 14_400 < 8 { 0.4 } else { 0.0 }
        })
        .collect()
}

#[test]
fn t2317_a_codec_frame_allocates_only_its_payload() {
    let frames = 68;
    let x = signal((frames + 1) * N);
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let run = |predict: bool| {
        let mut enc = Encoder::new(48.0);
        let mut dec = Decoder::new(7);
        let mut out = vec![0f64; N];
        let mut decoded = Vec::with_capacity(frames * N * 2);
        let mut worst = 0;
        for f in 0..frames {
            let before = allocs();
            let block = &x[f * N..f * N + 2 * N];
            let pkt = enc.encode(block, f % 16 == 0, 1e-4, N / 2, predict);
            dec.decode(&pkt, &pkt.payload.v, Damage { residual: 1.0, ..Default::default() }, N / 2, predict, f as u64, &mut out);
            let used = allocs() - before;
            if f >= 4 {
                worst = worst.max(used);
            }
            drop(pkt);
            // the codec is mono: a stream for the classes carries it on both channels
            decoded.extend(out.iter().flat_map(|v| [*v as f32, *v as f32]));
        }
        (decoded, worst)
    };
    for predict in [false, true] {
        let (a, worst) = run(predict);
        assert!(worst <= 1, "predict={predict}: a frame allocated {worst} times (the payload is one)");
        let (b, _) = run(predict);
        assert!(a.iter().map(|v| v.to_bits()).eq(b.iter().map(|v| v.to_bits())), "predict={predict}: not repeatable");
        let want = kt_time::testing::bytes_f32(&kt_time::testing::reference(&refs, &format!("t2317_predict_{predict}"), || {
            kt_time::testing::f32_bytes(&a)
        }));
        kt_engine::testkit::assert_audio_close(&a, &want, kt_engine::testkit::AudioTol::SIGNAL, &format!("predict={predict}"));
    }
}
