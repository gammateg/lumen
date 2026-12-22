use super::*;
type Vars = HashMap<String, f32>;
fn expr(s: &str, v: &Vars) -> R<f32> {
    if s.is_empty() || s.len() > 256 || !s.is_ascii() {
        return Err(format!("invalid expression: {s}"));
    }
    if let Ok(x) = s.parse::<f32>() {
        if x.is_finite() && x.abs() <= 1e6 {
            return Ok(x);
        }
        return Err("number out of range".into());
    }
    if let Some(x) = v.get(s) {
        return Ok(*x);
    }
    for ops in ["+-", "*/"] {
        let mut depth = 0;
        for (i, c) in s.char_indices().rev() {
            if c == ')' {
                depth += 1
            } else if c == '(' {
                depth -= 1
            } else if depth == 0
                && ops.contains(c)
                && i > 0
                && !"+-*/(".contains(s.as_bytes()[i - 1] as char)
            {
                let a = expr(&s[..i], v)?;
                let b = expr(&s[i + 1..], v)?;
                let x = match c {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    _ => a / b,
                };
                return if x.is_finite() && x.abs() <= 1e6 {
                    Ok(x)
                } else {
                    Err(format!("out of range: {s}"))
                };
            }
        }
    }
    if let Some(t) = s.strip_prefix('-') {
        return Ok(-expr(t, v)?);
    }
    if let Some((f, t)) = s.strip_suffix(')').and_then(|t| t.split_once('(')) {
        let x = expr(t, v)?;
        return match f {
            "" => Ok(x),
            "cos" => Ok(x.to_radians().cos()),
            "sin" => Ok(x.to_radians().sin()),
            "abs" => Ok(x.abs()),
            _ => Err(format!("unknown function {f}")),
        };
    }
    Err(format!("unknown value {s}"))
}
fn color(s: &str) -> R<V> {
    let t = s.trim_start_matches('#');
    if t.len() != 6 || !t.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("expected RRGGBB, got {s}"));
    }
    let n = u32::from_str_radix(t, 16).unwrap();
    let c = |i: u32| (((n >> i) & 255) as f32 / 255.).powf(2.2);
    Ok(V(c(16), c(8), c(0)))
}
#[cfg(test)]
pub fn parse(src: &str) -> R<Scene> {
    parse_at(src, std::path::Path::new("."))
}
pub fn parse_at(src: &str, base: &std::path::Path) -> R<Scene> {
    let mut s = Scene {
        scatter: 0.,
        denoise: true,
        maps: vec![],
        optics: [1., 0.018, 0.0, 0.0025],
        nature: true,
        items: vec![],
        eye: V(4., 3., 7.),
        target: V(0., 1., 0.),
        fov: 36.,
        sky: color("34268a")?,
        horizon: color("ff9f91")?,
        sun: V(-4., 6., 3.).unit(),
        light: V(1.6, 1.35, 1.1),
        floor: None,
        rim: V(0.2, 0.65, 1.4),
    };
    let lines: Vec<_> = src
        .lines()
        .map(|l| {
            l.split("//")
                .next()
                .unwrap()
                .split_whitespace()
                .collect::<Vec<_>>()
        })
        .collect();
    let mut vars = Vars::new();
    let mut mats = HashMap::<&str, Mat>::new();
    let mut stack: Vec<(usize, &str, usize, usize, Option<f32>)> = vec![];
    let mut pc = 0;
    let mut steps = 0;
    while pc < lines.len() {
        let ln = pc + 1;
        let a = &lines[pc];
        pc += 1;
        steps += 1;
        if steps > 100000 {
            return Err("expansion exceeds 100000 lines".into());
        }
        if a.is_empty() {
            continue;
        }
        (|| -> R<()> {
            let at = |i: usize| {
                a.get(i)
                    .copied()
                    .ok_or_else(|| format!("{} missing argument {i}", a[0]))
            };
            let n = |i| expr(at(i)?, &vars);
            let vec = |i: usize| Ok::<_, String>(V(n(i)?, n(i + 1)?, n(i + 2)?));
            let mat = |i| {
                let name = at(i)?;
                mats.get(name)
                    .copied()
                    .ok_or_else(|| format!("unknown material {name}"))
            };
            let count = |k| {
                if a.len() == k {
                    Ok(())
                } else {
                    Err(format!("{} expects {} arguments", a[0], k - 1))
                }
            };
            match a[0] {
                "let" | "repeat" => {
                    count(3)?;
                    let x = n(2)?;
                    if a[0] == "repeat" {
                        if !(1.0..=4096.).contains(&x) || x.fract() != 0. {
                            return Err("repeat expects integer 1..4096".into());
                        }
                        stack.push((pc, a[1], 0, x as usize, vars.insert(a[1].into(), 0.)));
                    } else {
                        vars.insert(a[1].into(), x);
                    }
                }
                "end" => {
                    count(1)?;
                    let (start, key, i, total, old) = stack.pop().ok_or("unexpected end")?;
                    if i + 1 < total {
                        pc = start;
                        vars.insert(key.into(), (i + 1) as f32);
                        stack.push((start, key, i + 1, total, old))
                    } else if let Some(x) = old {
                        vars.insert(key.into(), x);
                    } else {
                        vars.remove(key);
                    }
                }
                "camera" => {
                    count(8)?;
                    s.eye = vec(1)?;
                    s.target = vec(4)?;
                    s.fov = n(7)?;
                    if (s.eye - s.target).len() < 0.001 || !(1.0..=160.).contains(&s.fov) {
                        return Err("invalid camera".into());
                    }
                }
                "sky" => {
                    count(3)?;
                    s.sky = color(a[1])?;
                    s.horizon = color(a[2])?
                }
                "sun" => {
                    count(6)?;
                    s.sun = vec(1)?.unit();
                    s.light = color(a[4])? * n(5)?
                }
                "rim" => {
                    count(3)?;
                    s.rim = color(a[1])? * n(2)?
                }
                "mat" => {
                    count(6)?;
                    let m = Mat {
                        tex: 0,
                        surface: forest::surface(a[1]),
                        c: color(a[2])?,
                        metal: n(3)?,
                        rough: n(4)?,
                        glow: n(5)?,
                    };
                    if !(0.0..=1.).contains(&m.metal)
                        || !(0.0..=1.).contains(&m.rough)
                        || m.glow < 0.
                    {
                        return Err("invalid material".into());
                    }
                    mats.insert(a[1], m);
                }
                "optics" => {
                    count(5)?;
                    s.optics = [n(1)?, n(2)?, n(3)?, n(4)?];
                    if s.optics[1] > 1. {
                        return Err("sun radius must be at most 1".into());
                    }
                    if s.optics.iter().any(|&v| v < 0.) {
                        return Err("negative optics parameter".into());
                    }
                }
                "scatter" => {
                    count(2)?;
                    s.scatter = n(1)?;
                    if !(0.0..=1.).contains(&s.scatter) {
                        return Err("scatter expects 0..1".into());
                    }
                }
                "denoise" => {
                    count(2)?;
                    s.denoise = n(1)? > 0.;
                }
                "nature" => {
                    count(2)?;
                    s.nature = n(1)? > 0.;
                }
                "surface" => {
                    count(3)?;
                    let mut m = mat(1)?;
                    m.surface = forest::surface(&format!("{}_", a[2]));
                    if m.surface == 0 {
                        return Err("unknown surface".into());
                    }
                    mats.insert(a[1], m);
                }
                "texture" => {
                    if a.len() != 5 {
                        count(4)?
                    }
                    let mut m = mat(1)?;
                    let scale = n(3)?;
                    if scale <= 0. {
                        return Err("texture repeat must be positive".into());
                    }
                    let budget = 12000000 - s.maps.iter().map(|t| t.texels.len()).sum::<usize>();
                    s.maps
                        .push(assets::read(base, a[2], scale, a.get(4).copied(), budget)?);
                    m.tex = s.maps.len();
                    mats.insert(a[1], m);
                }
                "brush" | "stroke" | "curve" => {
                    let op = match at(1)? {
                        "add" => 0,
                        "carve" => 1,
                        _ => return Err("expected add or carve".into()),
                    };
                    if op == 1 && s.items.is_empty() {
                        return Err("carve needs an existing volume".into());
                    }
                    let m = mat(2)?;
                    let (r, k, pts) = if a[0] == "brush" {
                        count(8)?;
                        (n(6)?, n(7)?, vec![vec(3)?])
                    } else {
                        if a.len() < 11 || !(a.len() - 5).is_multiple_of(3) {
                            return Err(
                                "provide radius, softness and at least two XYZ triples".into()
                            );
                        }
                        let pts = (5..a.len()).step_by(3).map(vec).collect::<R<Vec<V>>>()?;
                        (n(3)?, n(4)?, pts)
                    };
                    if r <= 0. || k < 0. {
                        return Err("positive radius and nonnegative softness required".into());
                    }
                    let mut paths = vec![pts[0]];
                    if a[0] == "curve" {
                        for i in 0..pts.len() - 1 {
                            let a = pts[i.saturating_sub(1)];
                            let b = pts[i];
                            let c = pts[i + 1];
                            let d = pts[(i + 2).min(pts.len() - 1)];
                            for j in 1..=5 {
                                let t = j as f32 / 5.;
                                paths.push(
                                    b + ((c - a) * t
                                        + (a * 2. - b * 5. + c * 4. - d) * (t * t)
                                        + (b * 3. - c * 3. + d - a) * (t * t * t))
                                        * 0.5,
                                );
                            }
                        }
                    } else {
                        paths = pts
                    }
                    if paths.len() == 1 {
                        paths.push(paths[0]);
                    }
                    for pair in paths.windows(2) {
                        let dir = pair[1] - pair[0];
                        let h = dir.len() * 0.5;
                        let up = if h < 1e-8 { V(0., 1., 0.) } else { dir.unit() };
                        let x = up
                            .cross(if up.2.abs() < 0.95 {
                                V(0., 0., 1.)
                            } else {
                                V(1., 0., 0.)
                            })
                            .unit();
                        if s.items.len() >= 4096 {
                            return Err("shape limit 4096".into());
                        }
                        s.items.push(Shape {
                            pos: (pair[0] + pair[1]) * 0.5,
                            axes: [x, up, x.cross(up)],
                            kind: if h < 1e-8 { 0 } else { 4 },
                            size: V(r, h, 0.),
                            rad: 0.,
                            bound: h + r,
                            op,
                            k,
                            m,
                        });
                    }
                }

                "floor" => {
                    count(2)?;
                    s.floor = Some(mat(1)?)
                }
                _ => {
                    let (op, k, j) = match a[0] {
                        "cut" => (1, 0., 1),
                        "keep" => (2, 0., 1),
                        "softcut" => (1, n(1)?, 2),
                        "softkeep" => (2, n(1)?, 2),
                        "blend" => (0, n(1)?, 2),
                        _ => (0, 0., 0),
                    };
                    if k < 0. || op != 0 && s.items.is_empty() {
                        return Err("invalid boolean operation".into());
                    }
                    let pos = vec(j + 2)?;
                    let f = j + 5;
                    let (kind, size, rad, end) = match at(j)? {
                        "sphere" => (0, V(n(f)?, 0., 0.), 0., f + 1),
                        "box" => {
                            let r = n(f + 3)?;
                            (1, vec(f)? * 0.5 - W * r, r, f + 4)
                        }
                        "cyl" => {
                            let r = n(f + 2)?;
                            (2, V(n(f)? - r, n(f + 1)? * 0.5 - r, 0.), r, f + 3)
                        }
                        "ring" => (3, V(n(f)?, n(f + 1)?, 0.), 0., f + 2),
                        "capsule" => (4, V(n(f)?, n(f + 1)? * 0.5, 0.), 0., f + 2),
                        x => return Err(format!("unknown command {x}")),
                    };
                    let V(x, y, z) = size;
                    if rad < 0.
                        || x.min(y).min(z) < 0.
                        || x + rad <= 0.
                        || kind != 0 && y + rad <= 0.
                        || kind == 1 && z + rad <= 0.
                    {
                        return Err("invalid dimensions or bevel".into());
                    }
                    let r = if a.len() == end {
                        O
                    } else {
                        count(end + 3)?;
                        vec(end)?
                    };
                    let axes = [
                        V(1., 0., 0.).rot(r),
                        V(0., 1., 0.).rot(r),
                        V(0., 0., 1.).rot(r),
                    ];
                    let bound = if kind >= 3 { x + y } else { size.len() + rad };
                    if s.items.len() >= 4096 {
                        return Err("shape limit 4096".into());
                    }
                    s.items.push(Shape {
                        pos,
                        axes,
                        kind,
                        size,
                        rad,
                        bound,
                        m: mat(j + 1)?,
                        op,
                        k,
                    });
                }
            }
            Ok(())
        })()
        .map_err(|e| format!("line {ln}: {e}"))?
    }
    if let Some(t) = stack.last() {
        return Err(format!("line {}: missing end", t.0));
    }
    if s.items.is_empty() {
        return Err("no shapes".into());
    }
    Ok(s)
}
