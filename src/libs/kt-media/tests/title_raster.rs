//! t480 (generators, the title's determinism rule; determinism-relaxed D3): the vendored font through the shaper and the
//! rasterizer gives the stored raster within `FrameTol::GEOM`. It was a hash anchor guarding exact pins of harfrust and
//! ab_glyph; the pins now move on patch releases, and a release that moves the glyphs past the class is a reviewed re-store
//! (`KT_STORE_REFERENCES=t480_title`, `KT_STORE_WHY`).

#[test]
fn t480_the_title_raster_holds_its_stored_reference() {
    let p = kt_text::TextParams { text: "Привет, Kinotrain!\nтитр".into(), size: 0.12, ..kt_text::TextParams::default() };
    let got = kt_text::render_rgba(&p, 320, 180);
    let refs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("references");
    let want = kt_time::testing::reference(&refs, "t480_title", || got.to_vec());
    kt_gpu::assert_frames_close(&want, &got, 320, 180, kt_gpu::FrameTol::GEOM, "t480 title raster");
}
