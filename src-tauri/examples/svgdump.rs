fn main() {
    use tape_album_assistant_lib::cover::{svg::layout_to_svg, templates::default_jcard_layout};
    let layout = default_jcard_layout();
    let svg = layout_to_svg(&layout);
    std::fs::write("/tmp/jcard-preview.svg", &svg).unwrap();
    // 光栅化为 PNG 供肉眼检查（T1.5 用 resvg 默认选项即可）
    let options = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_str(&svg, &options).unwrap();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(
        tree.size().width() as u32,
        tree.size().height() as u32,
    )
    .unwrap();
    resvg::render(&tree, resvg::tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap.save_png("/tmp/jcard-preview.png").unwrap();
    println!("written svg {} bytes, png ok", svg.len());
}
