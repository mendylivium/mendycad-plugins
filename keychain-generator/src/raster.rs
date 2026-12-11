//! Shapes on a fine grid of cells: filled from outlines, grown and shrunk
//! with a distance transform, and traced back into smooth outlines.

pub type Pt = [f64; 2];

#[derive(Clone)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    /// The corner of cell (0, 0), in mm.
    pub x0: f64,
    pub y0: f64,
    /// The size of a cell, in mm.
    pub cell: f64,
}

pub type Mask = Vec<bool>;

impl Grid {
    /// A grid over the box, with `pad` mm around it and at most about `cells` cells.
    pub fn over(min: Pt, max: Pt, pad: f64, finest: f64, cells: f64) -> Grid {
        let (x0, y0) = (min[0] - pad, min[1] - pad);
        let (ww, hh) = (max[0] - min[0] + 2.0 * pad, max[1] - min[1] + 2.0 * pad);
        let cell = finest.max((ww * hh / cells).sqrt());
        Grid { w: (ww / cell).ceil() as usize + 1, h: (hh / cell).ceil() as usize + 1, x0, y0, cell }
    }

    pub fn empty(&self) -> Mask {
        vec![false; self.w * self.h]
    }

    fn centre(&self, i: usize, j: usize) -> Pt {
        [self.x0 + (i as f64 + 0.5) * self.cell, self.y0 + (j as f64 + 0.5) * self.cell]
    }

    /// Fills the cells inside the closed outlines (nonzero winding).
    pub fn fill(&self, m: &mut Mask, polys: &[Vec<Pt>]) {
        let mut xs: Vec<(f64, i32)> = vec![];
        for j in 0..self.h {
            let y = self.centre(0, j)[1];
            xs.clear();
            for p in polys {
                let n = p.len();
                for k in 0..n {
                    let (a, b) = (p[k], p[(k + 1) % n]);
                    if (a[1] <= y) != (b[1] <= y) {
                        let t = (y - a[1]) / (b[1] - a[1]);
                        xs.push((a[0] + t * (b[0] - a[0]), if b[1] > a[1] { 1 } else { -1 }));
                    }
                }
            }
            xs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut wind = 0;
            for k in 0..xs.len() {
                wind += xs[k].1;
                if wind != 0 && k + 1 < xs.len() {
                    let (xa, xb) = (xs[k].0, xs[k + 1].0);
                    let ia = ((xa - self.x0) / self.cell - 0.5).ceil().max(0.0) as usize;
                    let ib = ((xb - self.x0) / self.cell - 0.5).floor();
                    if ib < 0.0 {
                        continue;
                    }
                    for i in ia..=(ib as usize).min(self.w - 1) {
                        m[j * self.w + i] = true;
                    }
                }
            }
        }
    }

    /// Distance, in mm, from each cell to the nearest cell that is set.
    pub fn distance(&self, m: &Mask) -> Vec<f32> {
        let (w, h) = (self.w, self.h);
        const INF: f32 = 1e20;
        let mut d: Vec<f32> = m.iter().map(|&b| if b { 0.0 } else { INF }).collect();
        let n = w.max(h);
        let (mut f, mut out, mut v, mut z) = (vec![0f32; n], vec![0f32; n], vec![0usize; n], vec![0f32; n + 1]);
        // Columns, then rows (Felzenszwalb and Huttenlocher).
        for i in 0..w {
            for j in 0..h {
                f[j] = d[j * w + i];
            }
            edt1(&f[..h], &mut out[..h], &mut v, &mut z);
            for j in 0..h {
                d[j * w + i] = out[j];
            }
        }
        for j in 0..h {
            f[..w].copy_from_slice(&d[j * w..j * w + w]);
            edt1(&f[..w], &mut out[..w], &mut v, &mut z);
            d[j * w..j * w + w].copy_from_slice(&out[..w]);
        }
        let c = self.cell as f32;
        d.iter().map(|&s| s.sqrt() * c).collect()
    }

    /// Grown by `r` mm.
    pub fn dilate(&self, m: &Mask, r: f64) -> Mask {
        if r <= 0.0 {
            return m.clone();
        }
        let r = r as f32 + 1e-4;
        self.distance(m).iter().map(|&d| d <= r).collect()
    }

    /// Shrunk by `r` mm.
    pub fn erode(&self, m: &Mask, r: f64) -> Mask {
        if r <= 0.0 {
            return m.clone();
        }
        let inv: Mask = m.iter().map(|b| !b).collect();
        self.dilate(&inv, r).iter().map(|b| !b).collect()
    }

    /// Grown and shrunk back: notches narrower than 2r filled.
    pub fn close(&self, m: &Mask, r: f64) -> Mask {
        let grown = self.fill_holes(&self.dilate(m, r));
        self.erode(&grown, r)
    }

    /// Holes inside the shape filled: only its outer outlines kept.
    pub fn fill_holes(&self, m: &Mask) -> Mask {
        let (w, h) = (self.w, self.h);
        let mut out = vec![true; w * h];
        let mut stack = vec![];
        for i in 0..w {
            stack.push((i, 0));
            stack.push((i, h - 1));
        }
        for j in 0..h {
            stack.push((0, j));
            stack.push((w - 1, j));
        }
        while let Some((i, j)) = stack.pop() {
            let k = j * w + i;
            if m[k] || !out[k] {
                continue;
            }
            out[k] = false;
            if i > 0 {
                stack.push((i - 1, j));
            }
            if i + 1 < w {
                stack.push((i + 1, j));
            }
            if j > 0 {
                stack.push((i, j - 1));
            }
            if j + 1 < h {
                stack.push((i, j + 1));
            }
        }
        out
    }

    /// Each connected piece (8 neighbours): its cells' indices.
    pub fn pieces(&self, m: &Mask) -> Vec<Vec<usize>> {
        let (w, h) = (self.w as i64, self.h as i64);
        let mut seen = vec![false; m.len()];
        let mut out = vec![];
        for start in 0..m.len() {
            if !m[start] || seen[start] {
                continue;
            }
            let mut piece = vec![];
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(k) = stack.pop() {
                piece.push(k);
                let (i, j) = ((k % self.w) as i64, (k / self.w) as i64);
                for dj in -1..=1 {
                    for di in -1..=1 {
                        let (a, b) = (i + di, j + dj);
                        if a < 0 || b < 0 || a >= w || b >= h {
                            continue;
                        }
                        let n = (b * w + a) as usize;
                        if m[n] && !seen[n] {
                            seen[n] = true;
                            stack.push(n);
                        }
                    }
                }
            }
            out.push(piece);
        }
        out
    }

    /// The cells of a piece at its edge, as points in mm.
    pub fn edge_points(&self, m: &Mask, piece: &[usize]) -> Vec<Pt> {
        let w = self.w;
        piece
            .iter()
            .filter(|&&k| {
                let (i, j) = (k % w, k / w);
                i == 0 || j == 0 || i + 1 == w || j + 1 == self.h || !m[k - 1] || !m[k + 1] || !m[k - w] || !m[k + w]
            })
            .map(|&k| self.centre(k % w, k / w))
            .collect()
    }

    /// A round-ended band of `width` from a to b.
    pub fn band(&self, m: &mut Mask, a: Pt, b: Pt, width: f64) {
        let r = width / 2.0;
        let (lo, hi) = ([a[0].min(b[0]) - r, a[1].min(b[1]) - r], [a[0].max(b[0]) + r, a[1].max(b[1]) + r]);
        let ia = (((lo[0] - self.x0) / self.cell).floor().max(0.0) as usize).min(self.w - 1);
        let ib = (((hi[0] - self.x0) / self.cell).ceil().max(0.0) as usize).min(self.w - 1);
        let ja = (((lo[1] - self.y0) / self.cell).floor().max(0.0) as usize).min(self.h - 1);
        let jb = (((hi[1] - self.y0) / self.cell).ceil().max(0.0) as usize).min(self.h - 1);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        for j in ja..=jb {
            for i in ia..=ib {
                let p = self.centre(i, j);
                let t = if len2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
                let (ex, ey) = (p[0] - a[0] - t * dx, p[1] - a[1] - t * dy);
                if ex * ex + ey * ey <= r * r {
                    m[j * self.w + i] = true;
                }
            }
        }
    }

    /// The box of the cells set.
    pub fn bounds(&self, m: &Mask) -> Option<(Pt, Pt)> {
        let mut b: Option<(Pt, Pt)> = None;
        for (k, _) in m.iter().enumerate().filter(|(_, &s)| s) {
            let p = self.centre(k % self.w, k / self.w);
            b = Some(match b {
                None => (p, p),
                Some((lo, hi)) => ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]),
            });
        }
        b
    }

    pub fn at(&self, m: &Mask, p: Pt) -> bool {
        let i = ((p[0] - self.x0) / self.cell).floor();
        let j = ((p[1] - self.y0) / self.cell).floor();
        if i < 0.0 || j < 0.0 || i >= self.w as f64 || j >= self.h as f64 {
            return false;
        }
        m[j as usize * self.w + i as usize]
    }

    /// The outlines of the shape, closed, each a list of points in mm.
    /// Traced on the signed distance, so they run between the cells.
    pub fn trace(&self, m: &Mask) -> Vec<Vec<Pt>> {
        let (w, h) = (self.w, self.h);
        let inv: Mask = m.iter().map(|b| !b).collect();
        let (din, dout) = (self.distance(m), self.distance(&inv));
        // Below zero inside.
        let f = |i: usize, j: usize| -> f64 { (din[j * w + i] - dout[j * w + i]) as f64 };
        // A crossing on a cell edge: (i, j, 0) from (i,j) to (i+1,j); (i, j, 1) from (i,j) to (i,j+1).
        type Key = (usize, usize, u8);
        let mut next: std::collections::HashMap<Key, Key> = std::collections::HashMap::new();
        let mut point: std::collections::HashMap<Key, Pt> = std::collections::HashMap::new();
        let mut at = |k: Key| -> Pt {
            *point.entry(k).or_insert_with(|| {
                let (i, j, d) = k;
                let (a, b) = if d == 0 { (f(i, j), f(i + 1, j)) } else { (f(i, j), f(i, j + 1)) };
                let t = (a / (a - b)).clamp(0.0, 1.0);
                let c = self.centre(i, j);
                if d == 0 { [c[0] + t * self.cell, c[1]] } else { [c[0], c[1] + t * self.cell] }
            })
        };
        for j in 0..h - 1 {
            for i in 0..w - 1 {
                // Corners counter-clockwise: 0 (i,j), 1 (i+1,j), 2 (i+1,j+1), 3 (i,j+1).
                let v = [f(i, j), f(i + 1, j), f(i + 1, j + 1), f(i, j + 1)];
                let inside = v.map(|x| x < 0.0);
                let mut code = 0;
                for (n, s) in inside.iter().enumerate() {
                    if *s {
                        code |= 1 << n;
                    }
                }
                if code == 0 || code == 15 {
                    continue;
                }
                // The edges: 0 bottom (0-1), 1 right (1-2), 2 top (3-2), 3 left (0-3).
                let e = [(i, j, 0u8), (i + 1, j, 1u8), (i, j + 1, 0u8), (i, j, 1u8)];
                // Segments with the inside on the left.
                let segs: &[(usize, usize)] = match code {
                    1 => &[(3, 0)],
                    2 => &[(0, 1)],
                    3 => &[(3, 1)],
                    4 => &[(1, 2)],
                    6 => &[(0, 2)],
                    7 => &[(3, 2)],
                    8 => &[(2, 3)],
                    9 => &[(2, 0)],
                    11 => &[(2, 1)],
                    12 => &[(1, 3)],
                    13 => &[(1, 0)],
                    14 => &[(0, 3)],
                    5 | 10 => {
                        let mid = (v[0] + v[1] + v[2] + v[3]) / 4.0 < 0.0;
                        match (code, mid) {
                            (5, true) => &[(3, 2), (1, 0)],
                            (5, false) => &[(3, 0), (1, 2)],
                            (10, true) => &[(0, 3), (2, 1)],
                            _ => &[(0, 1), (2, 3)],
                        }
                    }
                    _ => &[],
                };
                for &(a, b) in segs {
                    let (ka, kb) = (e[a], e[b]);
                    at(ka);
                    at(kb);
                    next.insert(ka, kb);
                }
            }
        }
        let mut loops = vec![];
        let keys: Vec<Key> = next.keys().copied().collect();
        let mut used = std::collections::HashSet::new();
        for start in keys {
            if used.contains(&start) {
                continue;
            }
            let mut ring = vec![];
            let mut k = start;
            loop {
                if !used.insert(k) {
                    break;
                }
                ring.push(point[&k]);
                match next.get(&k) {
                    Some(&n) => k = n,
                    None => break,
                }
            }
            if ring.len() >= 4 {
                loops.push(ring);
            }
        }
        loops
    }
}

/// The squared distance transform of one row (Felzenszwalb and Huttenlocher).
fn edt1(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let p = v[k];
            let s = ((f[q] + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2.0 * q as f32 - 2.0 * p as f32);
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                // k == 0: replace.
                v[0] = q;
                z[0] = f32::NEG_INFINITY;
                z[1] = f32::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f32::INFINITY;
            break;
        }
    }
    k = 0;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let p = v[k];
        let dq = q as f32 - p as f32;
        d[q] = dq * dq + f[p];
    }
}

/// The length of a closed outline.
pub fn perimeter(p: &[Pt]) -> f64 {
    (0..p.len()).map(|k| dist(p[k], p[(k + 1) % p.len()])).sum()
}

pub fn dist(a: Pt, b: Pt) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Points spaced evenly along a closed outline, then smoothed a little.
pub fn smooth_ring(p: &[Pt], spacing: f64, passes: usize) -> Vec<Pt> {
    let total = perimeter(p);
    let n = ((total / spacing).round() as usize).max(12);
    let step = total / n as f64;
    let mut out = Vec::with_capacity(n);
    let (mut k, mut walked, mut next) = (0usize, 0.0, 0.0);
    while out.len() < n {
        let (a, b) = (p[k % p.len()], p[(k + 1) % p.len()]);
        let l = dist(a, b);
        if walked + l >= next || k > 4 * p.len() {
            let t = if l > 0.0 { ((next - walked) / l).clamp(0.0, 1.0) } else { 0.0 };
            out.push([a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])]);
            next += step;
        } else {
            walked += l;
            k += 1;
        }
    }
    // Taubin smoothing: takes off the steps of the cells without shrinking.
    for _ in 0..passes {
        for lambda in [0.5, -0.53] {
            let prev = out.clone();
            let m = prev.len();
            for i in 0..m {
                let (a, b, c) = (prev[(i + m - 1) % m], prev[i], prev[(i + 1) % m]);
                out[i] = [b[0] + lambda * ((a[0] + c[0]) / 2.0 - b[0]), b[1] + lambda * ((a[1] + c[1]) / 2.0 - b[1])];
            }
        }
    }
    out
}

/// Fewer points of a closed outline, none further than `tol` from it, and
/// never more than `gap` of the old points between two kept ones (so that a
/// spline through them does not bulge on the long straight runs).
pub fn thin_ring(p: &[Pt], tol: f64, gap: usize) -> Vec<Pt> {
    let n = p.len();
    if n < 8 || gap < 1 {
        return p.to_vec();
    }
    let mut keep = vec![false; n];
    // Douglas-Peucker on the ring opened at 0, closed again at its end.
    let at = |i: usize| p[i % n];
    let mut todo = vec![(0usize, n)];
    keep[0] = true;
    while let Some((a, b)) = todo.pop() {
        if b - a < 2 {
            continue;
        }
        let (pa, pb) = (at(a), at(b));
        let (dx, dy) = (pb[0] - pa[0], pb[1] - pa[1]);
        let l = (dx * dx + dy * dy).sqrt();
        let mut best = (0.0, a);
        for i in a + 1..b {
            let q = at(i);
            let d = if l > 0.0 { ((q[0] - pa[0]) * dy - (q[1] - pa[1]) * dx).abs() / l } else { dist(q, pa) };
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.0 > tol {
            keep[best.1 % n] = true;
            todo.push((a, best.1));
            todo.push((best.1, b));
        }
    }
    let mut out = vec![];
    let mut since = 0;
    for i in 0..n {
        since += 1;
        if keep[i] || since >= gap {
            out.push(p[i]);
            since = 0;
        }
    }
    out
}

/// Fewer points, none further than `tol` from the outline (Douglas-Peucker, closed).
pub fn simplify_ring(p: &[Pt], tol: f64) -> Vec<Pt> {
    if p.len() < 8 {
        return p.to_vec();
    }
    // Split at the point furthest from the first.
    let far = (0..p.len()).max_by(|&a, &b| dist(p[0], p[a]).total_cmp(&dist(p[0], p[b]))).unwrap();
    let mut a: Vec<Pt> = p[..=far].to_vec();
    let mut b: Vec<Pt> = p[far..].to_vec();
    b.push(p[0]);
    a = dp(&a, tol);
    b = dp(&b, tol);
    a.pop();
    b.pop();
    a.extend(b);
    a
}

fn dp(p: &[Pt], tol: f64) -> Vec<Pt> {
    if p.len() < 3 {
        return p.to_vec();
    }
    let (a, b) = (p[0], p[p.len() - 1]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = (dx * dx + dy * dy).sqrt();
    let mut best = (0.0, 0);
    for (i, q) in p.iter().enumerate().take(p.len() - 1).skip(1) {
        let d = if l > 0.0 { ((q[0] - a[0]) * dy - (q[1] - a[1]) * dx).abs() / l } else { dist(*q, a) };
        if d > best.0 {
            best = (d, i);
        }
    }
    if best.0 <= tol {
        return vec![a, b];
    }
    let mut left = dp(&p[..=best.1], tol);
    let right = dp(&p[best.1..], tol);
    left.pop();
    left.extend(right);
    left
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(c: Pt, s: f64) -> Vec<Pt> {
        vec![[c[0] - s, c[1] - s], [c[0] + s, c[1] - s], [c[0] + s, c[1] + s], [c[0] - s, c[1] + s]]
    }

    #[test]
    fn distance_and_trace() {
        let g = Grid::over([-10.0, -10.0], [10.0, 10.0], 5.0, 0.1, 1e6);
        let mut m = g.empty();
        g.fill(&mut m, &[square([0.0, 0.0], 5.0)]);
        let n = m.iter().filter(|b| **b).count() as f64 * g.cell * g.cell;
        assert!((n - 100.0).abs() < 3.0, "{n}");
        let grown = g.dilate(&m, 2.0);
        let b = g.bounds(&grown).unwrap();
        assert!((b.1[0] - 7.0).abs() < 0.15, "{:?}", b);
        let rings = g.trace(&m);
        assert_eq!(rings.len(), 1);
        let p = perimeter(&rings[0]);
        assert!((p - 40.0).abs() < 1.5, "{p}");
        // A hole: two rings.
        let mut ring = g.empty();
        g.fill(&mut ring, &[square([0.0, 0.0], 6.0), square([0.0, 0.0], 3.0).into_iter().rev().collect()]);
        assert_eq!(g.trace(&ring).len(), 2);
        assert_eq!(g.trace(&g.fill_holes(&ring)).len(), 1);
    }
}
