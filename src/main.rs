use std::{
    collections::HashMap,
    fs::{self, File},
    io::{BufWriter, Write},
    ops::*,
    time::Instant,
};
mod assets;
mod forest;
mod mesh;
mod render;
mod script;
type R<T> = Result<T, String>;
#[derive(Clone, Copy, Debug, Default)]
struct V(f32, f32, f32);
const O: V = V(0., 0., 0.);
const W: V = V(1., 1., 1.);
impl Add for V {
    type Output = Self;
    fn add(self, b: V) -> V {
        V(self.0 + b.0, self.1 + b.1, self.2 + b.2)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, b: V) -> V {
        self + b * (-1.)
    }
}
impl Mul<f32> for V {
    type Output = Self;
    fn mul(self, b: f32) -> V {
        V(self.0 * b, self.1 * b, self.2 * b)
    }
}
impl Mul for V {
    type Output = Self;
    fn mul(self, b: V) -> V {
        V(self.0 * b.0, self.1 * b.1, self.2 * b.2)
    }
}
impl V {
    fn dot(self, b: V) -> f32 {
        self.0 * b.0 + self.1 * b.1 + self.2 * b.2
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn unit(self) -> V {
        self * (1. / self.len().max(1e-10))
    }
    fn cross(self, b: V) -> V {
        let V(x, y, z) = self;
        V(y * b.2 - z * b.1, z * b.0 - x * b.2, x * b.1 - y * b.0)
    }
    fn rot(self, r: V) -> V {
        let V(x, y, z) = self;
        let (a, b) = r.0.to_radians().sin_cos();
        let (y, z) = (b * y - a * z, a * y + b * z);
        let (a, b) = r.1.to_radians().sin_cos();
        let (x, z) = (b * x + a * z, b * z - a * x);
        let (a, b) = r.2.to_radians().sin_cos();
        V(b * x - a * y, a * x + b * y, z)
    }
}
#[derive(Clone, Copy)]
struct Mat {
    tex: usize,
    surface: u8,
    c: V,
    metal: f32,
    rough: f32,
    glow: f32,
}
struct Shape {
    pos: V,
    axes: [V; 3],
    kind: u8,
    size: V,
    rad: f32,
    bound: f32,
    m: Mat,
    op: u8,
    k: f32,
}
struct Scene {
    scatter: f32,
    denoise: bool,
    maps: Vec<assets::Map>,
    optics: [f32; 4],
    nature: bool,
    items: Vec<Shape>,
    eye: V,
    target: V,
    fov: f32,
    sky: V,
    horizon: V,
    sun: V,
    light: V,
    floor: Option<Mat>,
    rim: V,
}
fn corner(x: f32, y: f32, z: f32) -> f32 {
    let d = x.max(y).max(z);
    if d <= 0. {
        d
    } else {
        V(x.max(0.), y.max(0.), z.max(0.)).len()
    }
}
impl Scene {
    #[inline(always)]
    fn map(&self, p: V) -> (f32, usize) {
        let (mut d, mut id) = (1e10f32, 0);
        for (i, s) in self.items.iter().enumerate() {
            let q = p - s.pos;
            let limit = s.bound + s.k + if s.op == 1 { -d } else { d };
            if s.op != 2 && (limit <= 0. || q.dot(q) > limit * limit) {
                continue;
            }
            let [a, b, c] = s.axes;
            let V(x, y, z) = V(q.dot(a), q.dot(b), q.dot(c));
            let V(u, v, w) = s.size;
            let t = match s.kind {
                0 => q.len() - u,
                1 => corner(x.abs() - u, y.abs() - v, z.abs() - w) - s.rad,
                2 => corner((x * x + z * z).sqrt() - u, y.abs() - v, -1e10) - s.rad,
                3 => V((x * x + z * z).sqrt() - u, y, 0.).len() - v,
                _ => V(x, (y.abs() - v).max(0.), z).len() - u,
            };
            if s.op == 0 {
                if t < d {
                    id = i
                }
                let h = (s.k - (d - t).abs()).max(0.);
                d = d.min(t) - h * h / (4. * s.k.max(1e-9))
            } else {
                let t = if s.op == 1 { -t } else { t };
                if t > d {
                    id = i
                }
                let h = (s.k - (d - t).abs()).max(0.);
                d = d.max(t) + h * h / (4. * s.k.max(1e-9));
            }
        }
        (d, id)
    }
}
const HELP: &str = "Lumen 0.6 | Rust + CUDA SDF
lumen new scene.lum
lumen api
lumen check scene.lum
lumen render scene.lum out.png [width=960] [height=720] [aa=1]
lumen watch scene.lum out.png [width=640] [height=480] [aa=1]
lumen mesh scene.lum out.stl [cells=96]
Use - for stdin instead of scene.lum (except new/watch).";
// Track external maps too. Do not publish a new revision before the complete
// PNG has been closed and moved into place.
fn map_versions(src: &str, base: &std::path::Path) -> Vec<Option<(u64, std::time::SystemTime)>> {
    let mut files = std::collections::BTreeSet::new();
    for line in src.lines() {
        let mut t = line.split_whitespace();
        if t.next() != Some("texture") {
            continue;
        }
        t.next();
        if let Some(name) = t.next() {
            files.insert(name);
        }
        t.next();
        if let Some(name) = t.next().filter(|n| !n.starts_with("//")) {
            files.insert(name);
        }
    }
    files
        .into_iter()
        .map(|name| {
            let m = fs::metadata(base.join(name)).ok()?;
            Some((m.len(), m.modified().ok()?))
        })
        .collect()
}

fn run() -> R<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let cmd = a.first().map(String::as_str).unwrap_or("--help");
    match cmd {
        "help" | "--help" | "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        "api" => {
            println!("{}", include_str!("../API.md"));
            return Ok(());
        }
        "new" if a.len() == 2 => {
            return File::create_new(&a[1])
                .and_then(|mut f| f.write_all(include_bytes!("../examples/orbit.lum")))
                .map_err(|e| e.to_string());
        }
        "check" if a.len() == 2 => (),
        "render" | "watch" if (3..=6).contains(&a.len()) => (),
        "mesh" if (3..=4).contains(&a.len()) => (),
        _ => return Err(HELP.into()),
    }
    let watch = cmd == "watch";
    if watch && a[1] == "-" {
        return Err("watch needs a file".into());
    }
    let num = |i: usize, default: usize, max: usize| -> R<usize> {
        match a.get(i) {
            None => Ok(default),
            Some(s) => s
                .parse()
                .ok()
                .filter(|n| (1..=max).contains(n))
                .ok_or_else(|| format!("{s}: expected 1..{max}")),
        }
    };
    if a.len() > 2
        && !a[2]
            .to_lowercase()
            .ends_with(if cmd == "mesh" { ".stl" } else { ".png" })
    {
        return Err("expected .png or .stl output".into());
    }
    if watch {
        num(3, 640, 8192)?;
        num(4, 480, 8192)?;
        num(5, 1, 6)?;
    }
    let mut prev = None;
    let base = std::path::Path::new(&a[1])
        .parent()
        .unwrap_or(std::path::Path::new("."));
    let mut rev = 0u64;
    let mut versions = Vec::new();
    loop {
        let src = if a[1] == "-" {
            std::io::read_to_string(std::io::stdin())
        } else {
            match fs::read_to_string(&a[1]) {
                Err(_) if watch && prev.is_some() => {
                    std::thread::sleep(std::time::Duration::from_millis(55));
                    continue;
                }
                other => other,
            }
        }
        .map_err(|e| e.to_string())?;
        let stamps = if watch {
            map_versions(&src, base)
        } else {
            Vec::new()
        };
        if prev.as_ref() != Some(&src) || versions != stamps {
            versions = stamps;
            rev += 1;
            let start = Instant::now();
            let result = (|| -> R<()> {
                let mut s = script::parse_at(
                    &src,
                    std::path::Path::new(&a[1])
                        .parent()
                        .unwrap_or(std::path::Path::new(".")),
                )?;
                if cmd == "check" {
                    println!("{{\"ok\":true,\"shapes\":{}}}", s.items.len());
                    return Ok(());
                }
                if fs::canonicalize(&a[1]).is_ok_and(|p| Some(p) == fs::canonicalize(&a[2]).ok()) {
                    return Err("output equals input".into());
                }
                if cmd == "mesh" {
                    mesh::save(&s, &a[2], num(3, 96, 512)?.max(4))?
                } else {
                    assets::nature(&mut s);
                    render::save(
                        &s,
                        &a[2],
                        num(3, if watch { 640 } else { 960 }, 8192)?,
                        num(4, if watch { 480 } else { 720 }, 8192)?,
                        num(5, 1, 6)?,
                        watch,
                    )?
                }
                eprintln!(
                    "{} | {} shapes | {:.3}s",
                    a[2],
                    s.items.len(),
                    start.elapsed().as_secs_f32()
                );
                Ok(())
            })();
            if !watch {
                return result;
            }
            match result {
                Err(e) => {
                    eprintln!("{e}");
                    println!(r#"{{"event":"error","revision":{rev}}}"#);
                }
                Ok(()) => println!(r#"{{"event":"frame","revision":{rev}}}"#),
            }
            prev = Some(src)
        }
        std::thread::sleep(std::time::Duration::from_millis(40))
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod framing;
