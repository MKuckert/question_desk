use resvg::{tiny_skia, usvg};

const SIZE: u32 = 512;

#[test]
fn the_png_icon_is_rendered_from_the_svg() {
    let svg = include_str!("../assets/app-icon/icon.svg");
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap();
    let mut rendered = tiny_skia::Pixmap::new(SIZE, SIZE).unwrap();
    let scale = SIZE as f32 / tree.size().width();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut rendered.as_mut(),
    );

    let png = include_bytes!("../assets/app-icon/icon.png");
    let icon = eframe::icon_data::from_png_bytes(png).unwrap();
    assert_eq!((icon.width, icon.height), (SIZE, SIZE));
    let differing = rendered
        .pixels()
        .iter()
        .zip(icon.rgba.as_chunks::<4>().0)
        .filter(|(rendered, icon)| {
            let c = rendered.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
                .iter()
                .zip(*icon)
                .any(|(a, b)| a.abs_diff(*b) > 8)
        })
        .count();
    assert!(
        differing < (SIZE * SIZE / 1000) as usize,
        "{differing} pixels differ: run `resvg -w {SIZE} icon.svg icon.png` in assets/app-icon"
    );
}
