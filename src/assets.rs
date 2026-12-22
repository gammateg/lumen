use super::*;
pub struct Map {
    pub texels: Vec<[f32; 4]>,
    pub w: u32,
    pub h: u32,
    pub scale: f32,
}
pub fn read(
    base: &std::path::Path,
    path: &str,
    scale: f32,
    rough: Option<&str>,
    available: usize,
) -> R<Map> {
    let load = |name: &str| -> R<image::DynamicImage> {
        let file = base.join(name);
        let (w, h) = image::image_dimensions(&file).map_err(|e| format!("{name}: {e}"))?;
        if w == 0 || h == 0 || w as usize * h as usize > available {
            return Err("texture budget exceeded (12M pixels total)".into());
        }
        image::open(&file).map_err(|e| e.to_string())
    };
    let rgb = load(path)?.into_rgb8();
    let (w, h) = rgb.dimensions();
    let r = if let Some(name) = rough {
        let img = load(name)?.into_luma8();
        if img.dimensions() != (w, h) {
            return Err("roughness size must match albedo".into());
        }
        Some(img)
    } else {
        None
    };
    let lut: [f32; 256] = std::array::from_fn(|i| (i as f32 / 255.).powf(2.2));
    let texels = rgb
        .pixels()
        .enumerate()
        .map(|(i, p)| {
            [
                lut[p[0] as usize],
                lut[p[1] as usize],
                lut[p[2] as usize],
                r.as_ref().map_or(-1., |x| x.as_raw()[i] as f32 / 255.),
            ]
        })
        .collect();
    Ok(Map {
        texels,
        w,
        h,
        scale,
    })
}
pub fn pack(data: &mut Vec<[f32; 4]>, s: &Scene, floor: Mat) {
    let base = data.len();
    data[8][3] = base as f32;
    data.push(s.optics);
    data.push([0., s.nature as u8 as f32, s.scatter, 0.]);
    let mut ids = vec![0.];
    for map in &s.maps {
        ids.push(data.len() as f32);
        data.push([map.w as f32, map.h as f32, map.scale, 0.]);
        data.extend_from_slice(&map.texels);
    }
    data[base + 1][0] = ids[floor.tex];
    for (i, a) in s.items.iter().enumerate() {
        data[17 + 7 * i][3] = ids[a.m.tex];
    }
}
// Generate individual double-sided leaves and grass blades in object space.
pub fn nature(s: &mut Scene) {
    if s.items.iter().filter(|a| a.m.surface == 10).count() > 800
        || !s.nature
        || !s.items.iter().any(|a| a.m.surface == 10)
        || s.items.iter().any(|a| a.op != 0 || a.k != 0.)
    {
        return;
    }
    let mut state = 1720839u32;
    let mut rand = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 8) as f32 / 16777216.
    };
    let mut out = Vec::new();
    let mut plant = |p: V, size: V, r: V, mat: Mat, kind: u8| {
        out.push(Shape {
            pos: p,
            axes: [
                V(1., 0., 0.).rot(r),
                V(0., 1., 0.).rot(r),
                V(0., 0., 1.).rot(r),
            ],
            kind,
            size,
            rad: 0.,
            bound: size.len(),
            op: 0,
            k: 0.,
            m: mat,
        })
    };
    for a in std::mem::take(&mut s.items) {
        if a.m.surface == 6 && a.kind == 1 {
            let mut a = a;
            a.kind = 5;
            a.size = a.size + W * a.rad;
            a.size.2 = 0.003;
            a.rad = 0.;
            s.items.push(a);
            continue;
        }
        if a.m.surface != 10 || out_of_range(a.pos, s.eye) {
            s.items.push(a);
            continue;
        }
        let dim = if a.kind == 0 {
            W * a.size.0
        } else {
            a.size + W * a.rad
        };
        let far = (a.pos - s.eye).len() > 24.;
        let clumps = (dim.len() * 6.).clamp(4., 14.) as usize;
        let size = if far { 0.245 } else { 0.111 };
        for j in 0..clumps {
            let t = j as f32 * 2.39996;
            let v = 2. * rand() - 1.;
            let h = (1. - v * v).sqrt();
            let d = V(h * t.cos(), v, h * t.sin()) * dim * (0.56 + rand() * 0.49);
            let mut branch = a.m;
            branch.c = V(0.055, 0.029, 0.01);
            branch.surface = 2;
            let unit = d.unit();
            let angle = V(
                unit.2.clamp(-1., 1.).asin().to_degrees(),
                0.,
                (-unit.0).atan2(unit.1).to_degrees(),
            );
            plant(
                a.pos + d * 0.49,
                V(0.011, d.len() * 0.49, 0.),
                angle,
                branch,
                4,
            );
            let tint = 0.69 + rand() * 0.74;
            for _ in 0..if far { 22 } else { 17 } {
                let offset = V(rand() - 0.5, rand() - 0.5, rand() - 0.5) * dim * 0.67;
                let p = a.pos + d * (0.52 + rand() * 0.64) + offset;
                let l = size * (0.52 + rand() * 0.8);
                let mut m = a.m;
                m.surface = 6;
                m.c =
                    m.c * V(
                        0.78 + rand() * 0.65,
                        0.86 + rand() * 0.4,
                        0.73 + rand() * 0.45,
                    ) * tint;
                plant(
                    p,
                    V(l * (0.36 + rand() * 0.28), l, 0.002),
                    V(rand() * 150. - 75., rand() * 360., rand() * 170. - 85.),
                    m,
                    5,
                );
            }
        }
    }
    if let Some(mut grass) = s.floor.filter(|m| m.surface == 4) {
        grass.surface = 6;
        grass.c = V(0.133, 0.184, 0.038);
        for _ in 0..2500 {
            let p = V(
                (rand() - 0.5) * 13. + s.target.0,
                0.,
                (rand() - 0.5) * 12. + s.target.2,
            );
            let h = 0.043 + 0.139 * rand();
            for _ in 0..5 {
                let mut m = grass;
                m.c = m.c * (rand() * 0.97 + 0.37);
                let r = V(9. + rand() * 44., rand() * 360., 0.);
                let l = h * (0.29 + 0.43 * rand());
                plant(
                    p + V(rand() * 0.086, 0., rand() * 0.086) + V(0., l, 0.).rot(r),
                    V(0.006 + rand() * 0.009, l, 0.001),
                    r,
                    m,
                    5,
                );
            }
        }
    }
    s.items.extend(out);
}
fn out_of_range(p: V, eye: V) -> bool {
    (p - eye).len() > 55.
}
