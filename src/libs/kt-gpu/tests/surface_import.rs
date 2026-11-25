//! An encoder's surface as the composing device takes it (export-into-surface D2, D5): who may draw into it
//! (t4126), and the import of a real dma-buf (t4135, opt-in: the one kind of memory no machine without a
//! card has for everybody).

use kt_gpu::surface::{same_card, takes};

fn card(name: &str, pci: &str) -> wgpu::AdapterInfo {
    let mut i = wgpu::AdapterInfo::new(wgpu::DeviceType::IntegratedGpu, wgpu::Backend::Vulkan);
    i.name = name.into();
    i.device_pci_bus_id = pci.into();
    i
}

/// Test t4126: a card with the feature whose address is the encoder's node's is taken; a processor, a device
/// without the feature, GL, and another card are refused, each in its own words.
#[test]
fn t4126_the_composing_device_must_be_the_encoders_card() {
    let f = wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF;
    let ours = card("a card", "0000:03:00.0");
    takes(&ours, f).unwrap();
    assert_eq!(same_card(&ours, Some("0000:03:00.0")).unwrap(), "0000:03:00.0");
    let takes_none = |i: &wgpu::AdapterInfo, f| assert_eq!(takes(i, f).unwrap_err(), "the device a card takes no dma-buf");
    takes_none(&ours, wgpu::Features::empty());
    takes_none(&wgpu::AdapterInfo { device_type: wgpu::DeviceType::Cpu, ..ours.clone() }, f);
    takes_none(&wgpu::AdapterInfo { backend: wgpu::Backend::Gl, ..ours.clone() }, f);
    assert_eq!(same_card(&ours, Some("0000:00:02.0")).unwrap_err(), "composes on 0000:03:00.0, encodes on 0000:00:02.0");
    assert_eq!(same_card(&ours, None).unwrap_err(), "composes on 0000:03:00.0, encodes on an unnamed card");
    // a system that names neither says nothing about their being one card
    assert!(same_card(&card("a card", ""), None).is_err());
}

/// The drop of an imported surface waits for nothing: the prerender's are on the window's own device, and a wait
/// for its newest submission, under the lock a present wants, stood once for each of 28 surfaces.
#[test]
fn t4126_a_surfaces_drop_waits_for_no_submission() {
    let s = include_str!("../src/surface.rs");
    let a = s.find("impl Drop for Surface").unwrap();
    let body = &s[a..a + s[a..].find("\n}").unwrap()];
    assert!(!body.contains("poll("), "{body}");
}

#[cfg(target_os = "linux")]
mod linux {
    use kt_engine::VideoGpuExec;
    use kt_engine::surface::{DmaBuf, DmaPlane};
    use kt_engine::yuv::{YuvLayout, YuvMatrix, YuvPix, convert};
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::fs::FileExt;

    /// `struct udmabuf_create`.
    #[repr(C)]
    struct Create {
        memfd: u32,
        flags: u32,
        offset: u64,
        size: u64,
    }

    /// A dma-buf of `size` bytes and the memory under it, or why there is none.
    fn udmabuf(size: u64) -> Result<(OwnedFd, std::fs::File), String> {
        let dev = std::fs::OpenOptions::new().read(true).write(true).open("/dev/udmabuf").map_err(|e| format!("/dev/udmabuf: {e}"))?;
        // SAFETY: plain system calls; the descriptors they return are owned at once
        unsafe {
            let fd = libc::memfd_create(c"kt-surface".as_ptr(), libc::MFD_ALLOW_SEALING);
            if fd < 0 {
                return Err("memfd_create".into());
            }
            let mem = std::fs::File::from_raw_fd(fd);
            mem.set_len(size).map_err(|e| e.to_string())?;
            libc::fcntl(fd, libc::F_ADD_SEALS, libc::F_SEAL_SHRINK);
            let c = Create { memfd: fd as u32, flags: 1, offset: 0, size };
            // UDMABUF_CREATE = _IOW('u', 0x42, struct udmabuf_create)
            let got = libc::ioctl(dev.as_raw_fd(), 0x4018_7542, &c);
            if got < 0 {
                return Err(format!("UDMABUF_CREATE: {}", std::io::Error::last_os_error()));
            }
            Ok((OwnedFd::from_raw_fd(got), mem))
        }
    }

    /// Test t4135: a dma-buf of NV12 is imported once and drawn twice; its bytes, read through its own
    /// memory, are the reference's planes. Where a machine has no dma-buf or the device takes none, the
    /// test says so; with `KT_EXPECT_DMABUF=1` that is a failure.
    #[test]
    fn t4135_a_real_dma_buf_is_imported_and_drawn() {
        let skip = |why: String| {
            assert!(std::env::var("KT_EXPECT_DMABUF").as_deref() != Ok("1"), "KT_EXPECT_DMABUF=1: {why}");
            eprintln!("t4135 skipped: {why}");
        };
        let Some(e) = kt_gpu::test_engine() else { return };
        let (w, h) = (320u32, 180u32);
        let pitch = 512u64;
        let size = pitch * h as u64 * 3 / 2;
        let (fd, mem) = match udmabuf(size.next_multiple_of(4096)) {
            Ok(b) => b,
            Err(why) => return skip(why),
        };
        let planes = [DmaPlane { object: 0, offset: 0, pitch }, DmaPlane { object: 0, offset: pitch * h as u64, pitch }];
        let d = DmaBuf { id: 1, w, h, objects: vec![fd], modifier: 0, planes };
        let surface = match e.import_surface(&d) {
            Ok(s) => s,
            Err(why) => return skip(why),
        };
        let layout = YuvLayout { pix: YuvPix::Nv12, matrix: YuvMatrix::Bt709, full: false };
        for k in [0u32, 1] {
            let rgba: Vec<u8> = (0..w * h * 4).map(|i| (i.wrapping_mul(37) >> (3 + k)) as u8).collect();
            e.draw_surface(&rgba, &layout, &surface).unwrap();
            let mut want = Vec::new();
            convert(&layout, &rgba, w, h, &mut want);
            let mut got = Vec::new();
            for (p, rows) in d.planes.iter().zip([h, h / 2]) {
                for y in 0..rows as u64 {
                    let mut row = vec![0u8; w as usize];
                    mem.read_exact_at(&mut row, p.offset + y * p.pitch).unwrap();
                    got.extend(row);
                }
            }
            assert!(got == want, "picture {k}: {} samples differ", got.iter().zip(&want).filter(|(a, b)| a != b).count());
        }
    }
}
