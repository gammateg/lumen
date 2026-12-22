use super::*;
// Negative tags denote links to the first node beyond the subtree.
// Positive tags identify shapes (one based). The GPU traversal needs no stack.
fn extent(a: &Shape) -> V {
    let V(x, y, z) = a.size;
    let [u, v, w] = a.axes;
    let abs = |q: V| V(q.0.abs(), q.1.abs(), q.2.abs());
    let axial = |r: f32| {
        V(
            (u.0 * u.0 + w.0 * w.0).sqrt(),
            (u.1 * u.1 + w.1 * w.1).sqrt(),
            (u.2 * u.2 + w.2 * w.2).sqrt(),
        ) * r
    };
    let e = match a.kind {
        0 => W * x,
        1 | 5 => abs(u) * x + abs(v) * y + abs(w) * z + W * a.rad,
        2 => axial(x) + abs(v) * y + W * a.rad,
        3 => axial(x) + W * y,
        _ => abs(v) * y + W * x,
    };
    e + W * 0.0004
}

// Match 0.5 tie breaking without uploading a second tree.
fn legacy_order(rank: &mut [usize], s: &Scene, ids: &mut [usize], start: usize) {
    let mut lo = W * 1e10;
    let mut hi = W * (-1e10);
    for &i in ids.iter() {
        let a = &s.items[i];
        let e = extent(a);
        let p = a.pos - e;
        let q = a.pos + e;
        lo = V(lo.0.min(p.0), lo.1.min(p.1), lo.2.min(p.2));
        hi = V(hi.0.max(q.0), hi.1.max(q.1), hi.2.max(q.2));
    }
    if ids.len() == 1 {
        rank[ids[0]] = start;
        return;
    }
    let d = hi - lo;
    let axis = |p: V| {
        if d.0 >= d.1.max(d.2) {
            p.0
        } else if d.1 > d.2 {
            p.1
        } else {
            p.2
        }
    };
    ids.sort_unstable_by(|&a, &b| axis(s.items[a].pos).total_cmp(&axis(s.items[b].pos)));
    let (a, b) = ids.split_at_mut(ids.len() / 2);
    // Visit the half closest to the camera first to get a useful initial bound.
    if axis(s.eye) > axis((lo + hi) * 0.5) {
        legacy_order(rank, s, b, start);
        legacy_order(rank, s, a, start + b.len())
    } else {
        legacy_order(rank, s, a, start);
        legacy_order(rank, s, b, start + a.len())
    }
}
#[derive(Clone, Copy)]
struct Bounds {
    lo: [f32; 3],
    hi: [f32; 3],
    n: usize,
}
impl Bounds {
    const EMPTY: Self = Self {
        lo: [f32::INFINITY; 3],
        hi: [f32::NEG_INFINITY; 3],
        n: 0,
    };
    fn add(&mut self, b: Self) {
        for k in 0..3 {
            self.lo[k] = self.lo[k].min(b.lo[k]);
            self.hi[k] = self.hi[k].max(b.hi[k]);
        }
        self.n += b.n;
    }
    fn cost(self) -> f32 {
        if self.n == 0 {
            return f32::INFINITY;
        }
        let [x, y, z] = std::array::from_fn(|k| self.hi[k] - self.lo[k]);
        (x * y + y * z + z * x) * self.n as f32
    }
}
#[derive(Clone, Copy)]
struct Item {
    rank: usize,
    b: Bounds,
    c: [f32; 3],
    id: usize,
}
fn tree(out: &mut Vec<[f32; 4]>, s: &Scene, ids: &mut [Item], start: usize, depth: usize) {
    let mut b = Bounds::EMPTY;
    let mut centers = Bounds::EMPTY;
    for x in ids.iter() {
        b.add(x.b);
        centers.add(Bounds {
            lo: x.c,
            hi: x.c,
            n: 1,
        });
    }
    let here = out.len();
    let [x, y, z] = b.lo;
    out.push([x, y, z, 0.]);
    let [x, y, z] = b.hi;
    out.push([x, y, z, 0.]);
    if ids.len() == 1 {
        out[here + 1][3] = ids[0].rank as f32;
        out[here][3] = (ids[0].id + 1) as f32;
        return;
    }
    // Binned surface area heuristic. Limit skew for coincident or pathological inputs.
    const N: usize = 12;
    let mut best = f32::INFINITY;
    let mut axis = 0;
    let mut mid = ids.len() / 2;
    if ids.len() > 2 && depth < 40 {
        for k in 0..3 {
            let span = centers.hi[k] - centers.lo[k];
            if span < 1e-8 {
                continue;
            }
            let scale = N as f32 / span;
            let mut bins = [Bounds::EMPTY; N];
            for x in ids.iter() {
                let i = (((x.c[k] - centers.lo[k]) * scale) as usize).min(N - 1);
                bins[i].add(x.b);
            }
            let mut right = [0.; N];
            let mut r = Bounds::EMPTY;
            for i in (1..N).rev() {
                r.add(bins[i]);
                right[i] = r.cost();
            }
            let mut l = Bounds::EMPTY;
            for i in 1..N {
                l.add(bins[i - 1]);
                let cost = l.cost() + right[i];
                if cost < best {
                    best = cost;
                    axis = k;
                    mid = l.n;
                }
            }
        }
    }
    ids.select_nth_unstable_by(mid, |a, b| a.c[axis].total_cmp(&b.c[axis]));
    let (a, b) = ids.split_at_mut(mid);
    let eye = [s.eye.0, s.eye.1, s.eye.2][axis];
    let (a, b) = if eye > b[0].c[axis] { (b, a) } else { (a, b) };
    tree(out, s, a, start, depth + 1);
    tree(out, s, b, start, depth + 1);
    out[here][3] = -(((out.len() - start) / 2) as f32);
}
pub fn append(data: &mut Vec<[f32; 4]>, s: &Scene) {
    let start = data.len();
    if !s.items.is_empty() && s.items.iter().all(|a| a.op == 0 && a.k == 0.) {
        let mut rank = vec![0; s.items.len()];
        legacy_order(&mut rank, s, &mut (0..s.items.len()).collect::<Vec<_>>(), 0);
        let mut ids: Vec<_> = s
            .items
            .iter()
            .enumerate()
            .map(|(id, a)| {
                let e = extent(a);
                let p = a.pos - e;
                let q = a.pos + e;
                Item {
                    rank: rank[id],
                    id,
                    c: [a.pos.0, a.pos.1, a.pos.2],
                    b: Bounds {
                        lo: [p.0, p.1, p.2],
                        hi: [q.0, q.1, q.2],
                        n: 1,
                    },
                }
            })
            .collect();
        tree(data, s, &mut ids, start, 0);
        data[5][3] = ((data.len() - start) / 2) as f32;
    }
    let offset = data.len();
    data[6][3] = offset as f32;
    for a in s.items.iter().filter(|a| a.m.surface == 8).take(16) {
        data.push([a.pos.0, a.pos.1, a.pos.2, a.m.glow]);
        data.push([a.m.c.0, a.m.c.1, a.m.c.2, 0.]);
    }
    data[7][3] = ((data.len() - offset) / 2) as f32;
}
pub fn surface(name: &str) -> u8 {
    match name.split_once('_').map(|x| x.0) {
        Some("wood") => 1,
        Some("bark") => 2,
        Some("slate") => 3,
        Some("moss") => 4,
        Some("stone") => 5,
        Some("leaf") => 6,
        Some("pane") => 7,
        Some("lamp") => 8,
        Some("iron") => 9,
        Some("crown") => 10,
        _ => 0,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forest_layout() {
        let s = script::parse(include_str!("../examples/Treehouse-Real.lum")).unwrap();
        let mut data = vec![[0.; 4]; 11 + 7 * s.items.len()];
        let start = data.len();
        append(&mut data, &s);
        assert_eq!(data[5][3] as usize, 2 * s.items.len() - 1);
        let mut ranks = vec![false; s.items.len()];
        let mut seen = vec![false; s.items.len()];
        let nodes = &data[start..data[6][3] as usize];
        for (i, pair) in nodes.chunks_exact(2).enumerate() {
            let t = pair[0][3] as i32;
            if t < 0 {
                let next = (-t) as usize;
                assert!(next > i && next <= nodes.len() / 2);
                for child in nodes[2 * (i + 1)..2 * next].chunks_exact(2) {
                    for k in 0..3 {
                        assert!(child[0][k] >= pair[0][k] && child[1][k] <= pair[1][k]);
                    }
                }
            } else {
                ranks[pair[1][3] as usize] = true;
                seen[t as usize - 1] = true
            }
        }
        assert!(ranks.iter().all(|v| *v));
        assert!(seen.iter().all(|v| *v));
        assert!(data[7][3] > 0.);
    }
}
