fn main() {
    use tape_album_assistant_lib::{
        audio::cue::parse_cue_file,
        cover::{layout::layout_from_track_list, svg::layout_to_svg},
        export::total_size_mm,
    };
    let cue = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/album-utf8.cue");
    let audio = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../audios/童安格-梦开始的地方/童安格.-.[梦开始的地方](1989)[WAV].wav");
    let track_list = parse_cue_file(&cue, Some(&audio)).expect("CUE 解析失败");
    let cover = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../audios/童安格-梦开始的地方/cover.jpg");
    let (layout, _updated) = layout_from_track_list(&track_list, Some(cover.as_path()));
    let svg = layout_to_svg(&layout);
    std::fs::write("/tmp/jcard-preview.svg", &svg).unwrap();
    // 用带系统字体的光栅化路径（与导出同源）
    let (w_mm, h_mm) = total_size_mm(&layout);
    let raster = tape_album_assistant_lib::cover::raster::rasterize(&svg, w_mm, h_mm, 200)
        .expect("光栅化失败");
    std::fs::write(
        "/tmp/jcard-preview.rgba",
        &raster.pixels,
    )
    .unwrap();
    // RGBA → PNG
    let img = image::RgbaImage::from_raw(raster.width, raster.height, raster.pixels).unwrap();
    img.save("/tmp/jcard-preview.png").unwrap();
    println!(
        "ok: {}x{} px, tracks={}",
        raster.width,
        raster.height,
        track_list.tracks.len()
    );
}
