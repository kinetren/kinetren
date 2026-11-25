//! t4126 (export-into-surface D2, D5): what a driver exports of its surface decides whether the composite
//! is drawn into it. No FFmpeg, no driver: the reading of the description alone, then the optional tables.

use kt_ffmpeg::surface::{DrmFrame, DrmLayer, DrmObject, DrmPlane, GR88, MOD_INVALID, Plane, R8, read};

const W: u32 = 1920;
const H: u32 = 1080;

fn layer(format: u32, object: i32, offset: i64, pitch: i64) -> DrmLayer {
    DrmLayer { format, planes: vec![DrmPlane { object, offset, pitch }] }
}

fn nv12() -> DrmFrame {
    DrmFrame {
        objects: vec![DrmObject { fd: 3, modifier: 0x0200_0000_0000_0001 }],
        layers: vec![layer(R8, 0, 0, 2048), layer(GR88, 0, 2048 * 1088, 2048)],
    }
}

/// Test t4126: two layers of one plane are taken with their offsets and pitches, in one memory object or two;
/// everything else is refused in its own words.
#[test]
fn t4126_what_the_driver_exports_decides() {
    let (m, p) = read(&nv12(), W, H).unwrap();
    assert_eq!(m, 0x0200_0000_0000_0001);
    assert_eq!(p, [Plane { object: 0, offset: 0, pitch: 2048 }, Plane { object: 0, offset: 2048 * 1088, pitch: 2048 }]);
    let mut two = nv12();
    two.objects.push(two.objects[0]);
    two.layers[1].planes[0] = DrmPlane { object: 1, offset: 0, pitch: 2048 };
    assert_eq!(read(&two, W, H).unwrap().1[1].object, 1);

    let why = |f: &dyn Fn(&mut DrmFrame)| {
        let mut d = nv12();
        f(&mut d);
        read(&d, W, H).unwrap_err()
    };
    let composed = why(&|d| {
        let uv = d.layers.remove(1).planes[0];
        d.layers[0].format = u32::from_le_bytes(*b"NV12");
        d.layers[0].planes.push(uv);
    });
    assert_eq!(composed, "the driver exports 1 layers, 2 planes");
    assert_eq!(why(&|d| d.layers.push(d.layers[1].clone())), "the driver exports 3 layers, 3 planes");
    assert_eq!(why(&|d| d.layers.clear()), "the driver exports 0 layers, 0 planes");
    assert_eq!(why(&|d| d.layers[1].format = u32::from_le_bytes(*b"RG88")), "the driver exports R8 and RG88");
    assert_eq!(why(&|d| d.objects[0].modifier = MOD_INVALID), "the driver exports memory of an unknown layout");
    assert_eq!(why(&|d| d.objects.clear()), "the driver exports a plane in memory object 0 of 0");
    assert_eq!(why(&|d| d.layers[1].planes[0].object = -1), "the driver exports a plane in memory object -1 of 1");
    assert_eq!(why(&|d| d.layers[0].planes[0].pitch = 1919), "the driver exports a plane at 0 with rows of 1919 bytes");
    let split = why(&|d| {
        d.objects.push(DrmObject { fd: 4, modifier: 0 });
        d.layers[1].planes[0].object = 1;
    });
    assert_eq!(split, "the driver exports planes of two layouts");
    // an odd width's chroma rows are a pair longer than half of it
    let odd = |uv| read(&DrmFrame { layers: vec![layer(R8, 0, 0, 97), layer(GR88, 0, 97 * 41, uv)], ..nv12() }, 97, 41);
    assert!(odd(98).is_ok() && odd(97).is_err());
}
