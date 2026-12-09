//! Letters from a font: their outlines in mm, as curves.

use crate::raster::{dist, Pt};
use ttf_parser::OutlineBuilder;

#[derive(Clone, Debug)]
pub enum Seg {
    Line(Pt, Pt),
    Quad(Pt, Pt, Pt),
    Cubic(Pt, Pt, Pt, Pt),
}

impl Seg {
    pub fn start(&self) -> Pt {
        match self {
            Seg::Line(a, _) | Seg::Quad(a, _, _) | Seg::Cubic(a, _, _, _) => *a,
        }
    }
    pub fn end(&self) -> Pt {
        match self {
            Seg::Line(_, b) | Seg::Quad(_, _, b) | Seg::Cubic(_, _, _, b) => *b,
        }
    }
    pub fn at(&self, t: f64) -> Pt {
        let u = 1.0 - t;
        match self {
            Seg::Line(a, b) => [a[0] * u + b[0] * t, a[1] * u + b[1] * t],
            Seg::Quad(a, c, b) => {
                let (k0, k1, k2) = (u * u, 2.0 * u * t, t * t);
                [a[0] * k0 + c[0] * k1 + b[0] * k2, a[1] * k0 + c[1] * k1 + b[1] * k2]
            }
            Seg::Cubic(a, c, d, b) => {
                let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                [
                    a[0] * k0 + c[0] * k1 + d[0] * k2 + b[0] * k3,
                    a[1] * k0 + c[1] * k1 + d[1] * k2 + b[1] * k3,
                ]
            }
        }
    }
    /// The direction it leaves its start.
    fn dir_start(&self) -> Pt {
        let s = self.start();
        let q = match self {
            Seg::Line(_, b) => *b,
            Seg::Quad(_, c, b) => if dist(s, *c) > 1e-9 { *c } else { *b },
            Seg::Cubic(_, c, d, b) => if dist(s, *c) > 1e-9 { *c } else if dist(s, *d) > 1e-9 { *d } else { *b },
        };
        unit([q[0] - s[0], q[1] - s[1]])
    }
    /// The direction it arrives at its end.
    fn dir_end(&self) -> Pt {
        let e = self.end();
        let q = match self {
            Seg::Line(a, _) => *a,
            Seg::Quad(a, c, _) => if dist(e, *c) > 1e-9 { *c } else { *a },
            Seg::Cubic(a, c, d, _) => if dist(e, *d) > 1e-9 { *d } else if dist(e, *c) > 1e-9 { *c } else { *a },
        };
        unit([e[0] - q[0], e[1] - q[1]])
    }
    fn curved(&self) -> bool {
        !matches!(self, Seg::Line(..))
    }
    fn len(&self) -> f64 {
        dist(self.start(), self.end())
    }
    fn map(&self, f: &impl Fn(Pt) -> Pt) -> Seg {
        match self {
            Seg::Line(a, b) => Seg::Line(f(*a), f(*b)),
            Seg::Quad(a, c, b) => Seg::Quad(f(*a), f(*c), f(*b)),
            Seg::Cubic(a, c, d, b) => Seg::Cubic(f(*a), f(*c), f(*d), f(*b)),
        }
    }
}

fn unit(v: Pt) -> Pt {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l > 0.0 { [v[0] / l, v[1] / l] } else { [0.0, 0.0] }
}

/// One closed outline of a letter.
pub type Contour = Vec<Seg>;

struct Builder {
    contours: Vec<Contour>,
    now: Contour,
    first: Pt,
    pen: Pt,
}

impl ttf_parser::OutlineBuilder for Builder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.first = [x as f64, y as f64];
        self.pen = self.first;
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let p = [x as f64, y as f64];
        if dist(p, self.pen) > 1e-9 {
            self.now.push(Seg::Line(self.pen, p));
        }
        self.pen = p;
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let p = [x as f64, y as f64];
        self.now.push(Seg::Quad(self.pen, [x1 as f64, y1 as f64], p));
        self.pen = p;
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let p = [x as f64, y as f64];
        self.now.push(Seg::Cubic(self.pen, [x1 as f64, y1 as f64], [x2 as f64, y2 as f64], p));
        self.pen = p;
    }
    fn close(&mut self) {
        if !self.now.is_empty() {
            if dist(self.pen, self.first) > 1e-9 {
                self.now.push(Seg::Line(self.pen, self.first));
            }
            self.contours.push(std::mem::take(&mut self.now));
        }
        self.pen = self.first;
    }
}

/// A line of text, laid out: its letters' outlines, in mm, its ink box
/// centred on (0, 0).
pub struct Line {
    pub contours: Vec<Contour>,
    /// Each letter's outer outlines (holes left out), flattened: what the base grows from.
    pub silhouettes: Vec<Vec<Pt>>,
    pub width: f64,
    pub height: f64,
}

/// Lays out `text` in `face`, `size` mm to the em, `spacing` mm between letters.
pub fn layout(face: &ttf_parser::Face, text: &str, size: f64, spacing: f64) -> Line {
    let scale = size / face.units_per_em() as f64;
    let mut contours: Vec<Contour> = vec![];
    let mut silhouettes = vec![];
    let mut cursor = 0.0;
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            cursor += size * 0.3 + spacing;
            continue;
        }
        let Some(id) = face.glyph_index(ch).or_else(|| face.glyph_index('?')) else { continue };
        let mut b = Builder { contours: vec![], now: vec![], first: [0.0; 2], pen: [0.0; 2] };
        let Some(bb) = face.outline_glyph(id, &mut b) else {
            cursor += face.glyph_hor_advance(id).unwrap_or(0) as f64 * scale + spacing;
            continue;
        };
        b.close();
        let dx = cursor - bb.x_min as f64 * scale;
        let place = |p: Pt| [p[0] * scale + dx, p[1] * scale];
        let glyph: Vec<Contour> = b.contours.iter().map(|c| c.iter().map(|s| s.map(&place)).collect()).collect();
        // A contour is an outer one if it winds like the biggest one.
        let flat: Vec<Vec<Pt>> = glyph.iter().map(|c| flatten(c, 6)).collect();
        let areas: Vec<f64> = flat.iter().map(|p| area(p)).collect();
        let big = areas.iter().cloned().fold(0.0f64, |m, a| if a.abs() > m.abs() { a } else { m });
        for (p, a) in flat.into_iter().zip(&areas) {
            if a.signum() == big.signum() && p.len() >= 3 {
                silhouettes.push(p);
            }
        }
        contours.extend(glyph);
        cursor += (bb.x_max - bb.x_min) as f64 * scale + spacing;
    }
    // Centre the ink box.
    let pts: Vec<Pt> = silhouettes.iter().flatten().copied().collect();
    if pts.is_empty() {
        return Line { contours: vec![], silhouettes: vec![], width: 0.0, height: 0.0 };
    }
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts {
        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
    }
    let c = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
    let shift = |p: Pt| [p[0] - c[0], p[1] - c[1]];
    Line {
        contours: contours.iter().map(|k| k.iter().map(|s| s.map(&shift)).collect()).collect(),
        silhouettes: silhouettes.iter().map(|p| p.iter().map(|q| shift(*q)).collect()).collect(),
        width: hi[0] - lo[0],
        height: hi[1] - lo[1],
    }
}

/// Moved by d.
pub fn moved(c: &Contour, d: Pt) -> Contour {
    c.iter().map(|s| s.map(&|p: Pt| [p[0] + d[0], p[1] + d[1]])).collect()
}

/// The outline as points, `n` to each curve.
pub fn flatten(c: &Contour, n: usize) -> Vec<Pt> {
    let mut out = vec![];
    for s in c {
        if s.curved() {
            for k in 0..n {
                out.push(s.at(k as f64 / n as f64));
            }
        } else {
            out.push(s.start());
        }
    }
    out
}

/// Signed area (positive counter-clockwise).
pub fn area(p: &[Pt]) -> f64 {
    let n = p.len();
    (0..n).map(|k| p[k][0] * p[(k + 1) % n][1] - p[(k + 1) % n][0] * p[k][1]).sum::<f64>() / 2.0
}

/// Whether any two outlines cross (then they cannot go in a sketch as they are).
pub fn any_cross(contours: &[Contour]) -> bool {
    let flat: Vec<Vec<Pt>> = contours.iter().map(|c| flatten(c, 8)).collect();
    let boxes: Vec<(Pt, Pt)> = flat
        .iter()
        .map(|p| {
            p.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(lo, hi), q| ([lo[0].min(q[0]), lo[1].min(q[1])], [hi[0].max(q[0]), hi[1].max(q[1])]))
        })
        .collect();
    for a in 0..flat.len() {
        for b in a + 1..flat.len() {
            let (la, ha) = boxes[a];
            let (lb, hb) = boxes[b];
            if la[0] > hb[0] || lb[0] > ha[0] || la[1] > hb[1] || lb[1] > ha[1] {
                continue;
            }
            let (p, q) = (&flat[a], &flat[b]);
            for i in 0..p.len() {
                let (p0, p1) = (p[i], p[(i + 1) % p.len()]);
                for j in 0..q.len() {
                    if cross(p0, p1, q[j], q[(j + 1) % q.len()]) {
                        return true;
                    }
                }
            }
        }
    }
    false
}

fn cross(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let o = |p: Pt, q: Pt, r: Pt| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let (d1, d2, d3, d4) = (o(c, d, a), o(c, d, b), o(a, b, c), o(a, b, d));
    (d1 > 0.0) != (d2 > 0.0) && (d3 > 0.0) != (d4 > 0.0) && d1 != 0.0 && d2 != 0.0 && d3 != 0.0 && d4 != 0.0
}

/// Sketch entities for one outline: lines for its straight parts, a spline
/// through each run of curves that meet smoothly.
pub fn entities(c: &Contour) -> Vec<serde_json::Value> {
    use serde_json::json;
    let segs: Vec<&Seg> = c.iter().filter(|s| s.len() > 1e-6 || s.curved()).collect();
    let n = segs.len();
    if n == 0 {
        return vec![];
    }
    // Corners: where one part meets the next with a kink, or a line meets anything.
    let smooth = |a: &Seg, b: &Seg| {
        if !a.curved() || !b.curved() {
            return false;
        }
        let (u, v) = (a.dir_end(), b.dir_start());
        u[0] * v[0] + u[1] * v[1] > 0.985
    };
    let corner: Vec<bool> = (0..n).map(|k| !smooth(segs[(k + n - 1) % n], segs[k])).collect();
    let r = |p: Pt| [(p[0] * 1e5).round() / 1e5, (p[1] * 1e5).round() / 1e5];
    if !corner.iter().any(|c| *c) {
        // One smooth loop, like an O.
        let mut pts = vec![];
        for s in &segs {
            for k in 0..samples(s) {
                pts.push(r(s.at(k as f64 / samples(s) as f64)));
            }
        }
        return vec![json!({ "type": "spline", "points": pts, "closed": true })];
    }
    let first = corner.iter().position(|c| *c).unwrap();
    let mut out = vec![];
    let mut k = 0;
    while k < n {
        let s = segs[(first + k) % n];
        if !s.curved() {
            out.push(json!({ "type": "line", "from": r(s.start()), "to": r(s.end()) }));
            k += 1;
            continue;
        }
        // A run of curves up to the next corner.
        let mut pts = vec![r(s.start())];
        loop {
            let t = segs[(first + k) % n];
            let m = samples(t);
            for j in 1..=m {
                pts.push(r(t.at(j as f64 / m as f64)));
            }
            k += 1;
            if k >= n || corner[(first + k) % n] {
                break;
            }
        }
        pts.dedup_by(|a, b| dist(*a, *b) < 1e-5);
        if pts.len() == 2 {
            out.push(json!({ "type": "line", "from": pts[0], "to": pts[1] }));
        } else if pts.len() > 2 {
            out.push(json!({ "type": "spline", "points": pts }));
        }
    }
    out
}

fn samples(s: &Seg) -> usize {
    match s {
        Seg::Line(..) => 1,
        Seg::Quad(..) => 2,
        Seg::Cubic(..) => 3,
    }
}
