use super::*;
use std::io::{Seek, SeekFrom};
fn triangle(w: &mut impl Write, a: V, mut b: V, mut c: V, out: V) -> std::io::Result<u32> {
    let mut n = (b - a).cross(c - a);
    if n.dot(n) == 0. {
        return Ok(0);
    }
    if n.dot(out) < 0. {
        std::mem::swap(&mut b, &mut c);
        n = n * (-1.)
    }
    for V(x, y, z) in [n.unit(), a, b, c] {
        for t in [x, y, z] {
            w.write_all(&t.to_le_bytes())?
        }
    }
    w.write_all(&[0, 0])?;
    Ok(1)
}
fn tetra(w: &mut impl Write, points: [usize; 4], p: &[V; 8], d: &[f32; 8]) -> std::io::Result<u32> {
    let mut ids = points;
    ids.sort_unstable_by_key(|&i| d[i] >= 0.);
    let [a, b, c, e] = ids;
    if d[a] >= 0. || d[e] < 0. {
        return Ok(0);
    }
    let edge = |i: usize, j: usize| p[i] + (p[j] - p[i]) * (d[i] / (d[i] - d[j]));
    let out = p[e] - p[a];
    if d[b] >= 0. {
        triangle(w, edge(a, b), edge(a, c), edge(a, e), out)
    } else if d[c] < 0. {
        triangle(w, edge(a, e), edge(b, e), edge(c, e), out)
    } else {
        let u = edge(a, c);
        let v = edge(a, e);
        let x = edge(b, c);
        let y = edge(b, e);
        Ok(triangle(w, u, v, x, out)? + triangle(w, v, y, x, out)?)
    }
}
pub fn save(s: &Scene, path: &str, n: usize) -> R<()> {
    let (mut low, mut high) = (W * 1e12, W * (-1e12));
    let mut pad = 0.;
    for t in &s.items {
        if t.op != 0 {
            continue;
        }
        let V(x, y, z) = t.pos;
        let r = t.bound;
        pad += t.k * 0.25;
        low = V(low.0.min(x - r), low.1.min(y - r), low.2.min(z - r));
        high = V(high.0.max(x + r), high.1.max(y + r), high.2.max(z + r))
    }
    let V(x, y, z) = high - low;
    let step = (x.max(y).max(z) + 2. * pad) * 1.06 / n as f32;
    let origin = (high + low) * 0.5 - W * (step * n as f32 * 0.5);
    let point = |i, j, k| origin + V(i as f32, j as f32, k as f32) * step;
    let m = n + 1;
    let layer = |k| {
        (0..m * m)
            .map(|i| s.map(point(i % m, i / m, k)).0)
            .collect::<Vec<_>>()
    };
    let mut prev = layer(0);
    let mut write = || -> std::io::Result<u32> {
        let mut w = BufWriter::new(File::create(path)?);
        w.write_all(&[0; 84])?;
        let mut count = 0;
        for k in 0..n {
            let next = layer(k + 1);
            for j in 0..n {
                for i in 0..n {
                    let idx = j * m + i;
                    let d = std::array::from_fn(|b: usize| {
                        let a = idx + (b & 1) + ((b >> 1) & 1) * m;
                        if b < 4 { prev[a] } else { next[a] }
                    });
                    if d.iter().all(|x| *x >= 0.) || d.iter().all(|x| *x < 0.) {
                        continue;
                    }
                    let p = std::array::from_fn(|b| {
                        point(i + (b & 1), j + ((b >> 1) & 1), k + (b >> 2))
                    });
                    for t in [
                        [0, 1, 3, 7],
                        [0, 3, 2, 7],
                        [0, 2, 6, 7],
                        [0, 6, 4, 7],
                        [0, 4, 5, 7],
                        [0, 5, 1, 7],
                    ] {
                        count += tetra(&mut w, t, &p, &d)?
                    }
                }
            }
            prev = next
        }
        w.seek(SeekFrom::Start(80))?;
        w.write_all(&count.to_le_bytes())?;
        w.flush()?;
        Ok(count)
    };
    let count = write().map_err(|e| e.to_string())?;
    if count == 0 {
        return Err("empty mesh, increase resolution or check CSG".into());
    }
    eprintln!("{count} triangles");
    Ok(())
}
