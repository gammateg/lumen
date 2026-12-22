use super::*;
#[test]
fn composition() {
    let s = script::parse(include_str!("../examples/Treehouse-Real.lum")).unwrap();
    let f = (s.target - s.eye).unit();
    let r = f.cross(V(0., 1., 0.)).unit();
    let u = r.cross(f);
    let mut worst = 0f32;
    for (label, p) in [
        ("entry", V(-0.88, 4.88, 1.77)),
        ("round", V(0., 6.55, 1.796)),
        ("front", V(0.91, 4.58, 1.699)),
        ("side", V(2.1, 4.58, -0.05)),
        ("swing", V(4.32, 0.65, -0.69)),
        ("ridge", V(0., 8.01, 2.2)),
        ("ladder", V(-0.46, 0., 4.09)),
        ("chimney", V(1.43, 8.61, -0.86)),
    ] {
        let ray = p - s.eye;
        let den = f.dot(ray) * (s.fov.to_radians() * 0.5).tan();
        let x = r.dot(ray) / den;
        let y = u.dot(ray) / den;
        worst = worst.max(x.abs()).max(y.abs());
        let mut crossed = 0;
        for i in 0..195 {
            let q = s.eye + ray * (i as f32 / 200.);
            let (d, k) = s.map(q);
            if d < 0. && [2, 6, 10].contains(&s.items[k].m.surface) {
                crossed += 1
            }
        }
        println!("{label} {x:.3} {y:.3} branches {crossed}");
        assert_eq!(crossed, 0);
    }
    assert!(worst < 0.96);
}
