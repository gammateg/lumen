use super::*;
const BASIC: &str = "mat a ffffff 0 .2 0\n";
fn scene(body: &str) -> Scene {
    script::parse(&format!("{BASIC}{body}")).unwrap()
}
#[test]
fn loops() {
    let s = scene("repeat i 3\nrepeat j 2\nsphere a i*2 j sin(90) 1\nend\nend");
    assert_eq!(s.items.len(), 6);
    assert!(s.map(V(4., 1., 1.)).0 < -0.99)
}
#[test]
fn csg() {
    let s = scene("box a 0 0 0 4 4 4 .1\ncut cyl a 0 0 0 .5 6 0\nkeep sphere a 0 0 0 1");
    assert!(s.map(O).0 > 0.);
    assert!(s.map(V(0.75, 0., 0.)).0 < 0.);
    assert!(s.map(V(1.5, 0., 0.)).0 > 0.)
}
#[test]
fn bad_input() {
    for line in [
        "repeat i 5",
        "sphere a 1/0 0 0 1",
        "box a 1",
        "ring b 0 0 0 1 1",
        "sphere a 0 0 0 -1",
        "end",
    ] {
        assert!(
            script::parse(&format!("{BASIC}{line}"))
                .err()
                .unwrap()
                .contains("line 2")
        )
    }
}
#[test]
fn bevel_rotation() {
    let s = scene("cyl a 0 0 0 .5 4 .1 0 0 90");
    assert!(s.map(V(1., 0., 0.)).0 < 0.);
    assert!(s.map(V(0., 1., 0.)).0 > 0.)
}
#[test]
fn smooth_union() {
    let s = scene("sphere a -1 0 0 1\nblend .4 sphere a 1 0 0 1");
    assert!((s.map(O).0 + 0.1).abs() < 0.0001)
}
#[test]
fn examples() {
    for src in [
        include_str!("../examples/orbit.lum"),
        include_str!("../examples/core.lum"),
    ] {
        assert!(script::parse(src).is_ok())
    }
}
#[test]
fn brush_and_curve() {
    let s = scene(
        "brush add a 0 0 0 1 0.1\ncurve add a .1 .02 0 0 0 1 1 0 2 1 0\nbrush carve a 0 0 0 .26 .08",
    );
    assert_eq!(s.items.len(), 12);
    assert!(s.map(O).0 > 0.25);
    assert!(s.map(V(1., 1., 0.)).0 < 0.);
    assert!(s.map(V(2., 1., 0.)).0 < 0.);
    assert!(s.map(V(0., 0., 0.6)).0 < 0.);
}
#[test]
fn soft_operators() {
    let s = scene("sphere a 0 0 0 1\nsoftcut .2 sphere a 2 0 0 1");
    assert!((s.map(V(1., 0., 0.)).0 - 0.05).abs() < 0.0001);
    let s = scene("sphere a 0 0 0 1\nsoftkeep .2 sphere a 0 0 0 1");
    assert!((s.map(V(1., 0., 0.)).0 - 0.05).abs() < 0.0001);
}
#[test]
fn maps_and_forest() {
    let s = script::parse_at(
        include_str!("../examples/Tiles.lum"),
        std::path::Path::new("examples"),
    )
    .unwrap();
    assert_eq!(s.maps[0].texels.len(), 512 * 512);
    assert!(s.maps[0].texels.iter().all(|v| v[3] >= 0. && v[3] <= 1.));
    let mut scene = script::parse(include_str!("../examples/Dusk.lum")).unwrap();
    let base = scene.items.len();
    assets::nature(&mut scene);
    assert!(scene.items.len() > base);
    assert!(scene.items.iter().any(|a| a.kind == 5));
}
#[test]
fn rejects_bad_brush() {
    for line in [
        "brush add a 0 1 0 0 .1",
        "stroke carve a .1 .1 0 0 0 1 1 1",
        "curve add a .1 .2 0 0 0 1",
        "optics 1 3 0 0",
    ] {
        assert!(script::parse(&format!("{BASIC}{line}")).is_err());
    }
}
