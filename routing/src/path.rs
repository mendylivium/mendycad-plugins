//! Where a route goes: square legs from port to port, each way round it
//! could go, the shortest with the fewest elbows first.

pub type V = [f64; 3];

pub fn add(a: V, b: V, k: f64) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

pub fn sub(a: V, b: V) -> V {
    add(a, b, -1.0)
}

pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}

pub fn dist(a: V, b: V) -> f64 {
    len(sub(a, b))
}

pub fn unit(a: V) -> Option<V> {
    let n = len(a);
    (n > 1e-9).then(|| [a[0] / n, a[1] / n, a[2] / n])
}

/// Square to `u`: up if it can be, else along X.
pub fn beside(u: V) -> V {
    let flat = |v: V| unit(add(v, u, -dot(v, u))).filter(|_| dot(v, u).abs() < 0.99);
    flat([0.0, 1.0, 0.0]).or_else(|| flat([1.0, 0.0, 0.0])).unwrap_or([0.0, 0.0, 1.0])
}

/// `v` turned round `u` by an angle, in degrees.
pub fn turned(v: V, u: V, deg: f64) -> V {
    let (s, c) = deg.to_radians().sin_cos();
    let w = cross(u, v);
    let along = dot(u, v) * (1.0 - c);
    [0, 1, 2].map(|i| v[i] * c + w[i] * s + u[i] * along)
}

/// Points without the ones on a straight line; None if it turns back on
/// itself, or stands still.
pub fn corners(path: &[V]) -> Option<Vec<V>> {
    let mut out: Vec<V> = vec![];
    for &p in path {
        if out.last().is_some_and(|q| dist(*q, p) < 1e-6) {
            continue;
        }
        if let [.., a, b] = out[..] {
            let (u, v) = (unit(sub(b, a))?, unit(sub(p, b))?);
            let c = dot(u, v);
            if c > 1.0 - 1e-9 {
                out.pop();
            } else if c < -0.87 {
                return None;
            }
        }
        out.push(p);
    }
    (out.len() > 1).then_some(out)
}

/// A glued elbow goes on pipes that are this much, in degrees, off its angle:
/// the sockets give a little. A drain that falls by 3 % turns down by 88.3°.
pub const PLAY: f64 = 2.0;

/// The angle of the glued elbow for a turn, if there is one.
pub fn made_for(angle: f64) -> Option<f64> {
    [45.0, 90.0].into_iter().find(|a| (angle - a).abs() <= PLAY)
}

/// Why a way cannot fall as it is told to.
#[derive(Debug, PartialEq)]
pub struct Stiff {
    /// How much lower its end would have to be, mm; higher below 0.
    pub lower: f64,
}

fn flat(a: V, b: V) -> bool {
    (a[1] - b[1]).abs() < 1e-6
}

fn upright(a: V, b: V) -> bool {
    (a[0] - b[0]).hypot(a[2] - b[2]) < 1e-6
}

/// A way that was found on the level, as a drain: each level leg falls by
/// `slope` (mm for each mm), and all after it goes down as well. With `end`
/// the way has to come out at that height, and an upright leg is made longer
/// or shorter for it: the last that can.
pub fn drain(way: &[V], slope: f64, end: Option<f64>) -> Result<Vec<V>, Stiff> {
    let mut lost = 0.0;
    let mut out = vec![way[0]];
    for w in way.windows(2) {
        if flat(w[0], w[1]) {
            lost += dist(w[0], w[1]) * slope;
        }
        out.push([w[1][0], w[1][1] - lost, w[1][2]]);
    }
    let Some(end) = end else { return Ok(out) };
    let last = out.len() - 1;
    let up = end - out[last][1];
    if up.abs() < 1e-6 {
        return Ok(out);
    }
    let gives = |k: &usize| {
        let h = out[k + 1][1] - out[*k][1];
        upright(out[*k], out[k + 1]) && (h + up) * h > 0.0
    };
    if let Some(k) = (0..last).rev().find(gives) {
        out[k + 1..].iter_mut().for_each(|p| p[1] += up);
        return Ok(out);
    }
    // Less than a millimetre, from rounded ports: shared among the legs.
    if up.abs() < 1.0 && lost.abs() > 1.0 {
        let k = (lost - up) / lost;
        return drain(way, slope * k, None);
    }
    Err(Stiff { lower: up })
}

/// How much of a leg an elbow takes: that of a radius, or a fitting whose
/// length to the stop is told for 90° and for 45°.
#[derive(Clone, Copy, Debug)]
pub struct Bend {
    /// At 90°.
    pub square: f64,
    pub half: Option<f64>,
}

impl From<f64> for Bend {
    fn from(radius: f64) -> Bend {
        Bend { square: radius, half: None }
    }
}

impl Bend {
    fn takes(&self, angle: f64) -> f64 {
        match self.half {
            Some(half) => match made_for(angle.to_degrees()) {
                Some(45.0) => half,
                Some(_) => self.square,
                None => self.square * (angle / 2.0).tan(),
            },
            None => self.square * (angle / 2.0).tan(),
        }
    }
}

/// How much of its legs the elbow at each point takes.
pub fn cuts(path: &[V], bend: impl Into<Bend>) -> Vec<f64> {
    let bend = bend.into();
    (0..path.len())
        .map(|i| {
            if i == 0 || i + 1 == path.len() {
                return 0.0;
            }
            let (Some(u), Some(v)) = (unit(sub(path[i], path[i - 1])), unit(sub(path[i + 1], path[i]))) else { return 0.0 };
            bend.takes(dot(u, v).clamp(-1.0, 1.0).acos())
        })
        .collect()
}

/// The first leg too short for its elbows, and what they need.
pub fn short(path: &[V], bend: impl Into<Bend>, ends: [f64; 2]) -> Option<usize> {
    let cut = cuts(path, bend);
    (0..path.len() - 1).find(|&i| {
        let first = if i == 0 { ends[0] } else { 0.0 };
        let last = if i + 2 == path.len() { ends[1] } else { 0.0 };
        dist(path[i], path[i + 1]) + 1e-6 < cut[i] + cut[i + 1] + first + last
    })
}

/// How near two lines come.
fn apart(a: V, b: V, c: V, d: V) -> f64 {
    let (u, v, w) = (sub(b, a), sub(d, c), sub(a, c));
    let (uu, uv, vv, uw, vw) = (dot(u, u), dot(u, v), dot(v, v), dot(u, w), dot(v, w));
    let den = uu * vv - uv * uv;
    let mut best = f64::MAX;
    let mut try_at = |s: f64, t: f64| best = best.min(dist(add(a, u, s.clamp(0.0, 1.0)), add(c, v, t.clamp(0.0, 1.0))));
    if den > 1e-9 {
        let s = ((uv * vw - vv * uw) / den).clamp(0.0, 1.0);
        try_at(s, (uv * s + vw) / vv);
    }
    for s in [0.0, 1.0] {
        try_at(s, (uv * s + vw) / vv);
    }
    for t in [0.0, 1.0] {
        try_at((uv * t - uw) / uu, t);
    }
    best
}

fn crosses(path: &[V], od: f64) -> bool {
    (0..path.len() - 1).any(|i| (i + 2..path.len() - 1).any(|j| apart(path[i], path[i + 1], path[j], path[j + 1]) < od))
}

pub struct Ask {
    pub points: Vec<V>,
    /// The way out of the port at the start and at the end, if it is one.
    pub out: [Option<V>; 2],
    pub od: f64,
    pub bend: Bend,
    /// Its fittings are sockets: there is always a pipe between two.
    pub glued: bool,
    /// What a flange takes at each end.
    pub ends: [f64; 2],
    /// At least this much straight out of a port.
    pub stub: f64,
    /// The shortest pipe between two fittings; a quarter of the diameter
    /// out of a port where it is not told.
    pub least: Option<f64>,
    /// What is in the way.
    pub boxes: Vec<Block>,
}

/// The box round something in the assembly.
#[derive(Clone, Debug)]
pub struct Block {
    pub name: String,
    pub lo: V,
    pub hi: V,
    /// The port at the start, or at the end, is on it: the pipe may leave
    /// through its box.
    pub own: [bool; 2],
}

/// Room left between a pipe and what it is led round.
const CLEAR: f64 = 25.0;

impl Block {
    /// How much of a line lies in the box, made larger by `by`.
    fn within(&self, a: V, b: V, by: f64) -> f64 {
        let d = sub(b, a);
        let (mut from, mut to) = (0.0f64, 1.0f64);
        for i in 0..3 {
            let (lo, hi) = (self.lo[i] - by, self.hi[i] + by);
            if d[i].abs() < 1e-9 {
                if a[i] <= lo || a[i] >= hi {
                    return 0.0;
                }
                continue;
            }
            let (x, y) = ((lo - a[i]) / d[i], (hi - a[i]) / d[i]);
            (from, to) = (from.max(x.min(y)), to.min(x.max(y)));
        }
        (to - from).max(0.0) * len(d)
    }
}

impl Ask {
    /// What a way runs into, by its place in `boxes`; and how much of it lies
    /// in the boxes of what its own ports are on.
    pub fn hits(&self, path: &[V]) -> (Vec<usize>, f64) {
        let (mut into, mut own) = (vec![], 0.0);
        let r = self.od / 2.0 - 0.5;
        for (k, w) in path.windows(2).enumerate() {
            // (Not behind its ends: what the pipe is joined to goes on there.)
            let (mut w, u) = ([w[0], w[1]], unit(sub(w[1], w[0])).unwrap_or([0.0; 3]));
            let l = dist(w[0], w[1]);
            if k == 0 {
                w[0] = add(w[0], u, r.min(l / 2.0));
            }
            if k + 2 == path.len() {
                w[1] = add(w[1], u, -r.min(l / 2.0));
            }
            for (i, b) in self.boxes.iter().enumerate() {
                let l = b.within(w[0], w[1], r);
                if l < 0.5 || k == 0 && b.own[0] || k + 2 == path.len() && b.own[1] {
                    continue;
                }
                if b.own[0] || b.own[1] {
                    own += l;
                } else if !into.contains(&i) {
                    into.push(i);
                }
            }
        }
        (into, own)
    }

    /// Does it go lower than all there is?
    fn under(&self, path: &[V]) -> bool {
        let low = self.boxes.iter().map(|b| b.lo[1]).chain(self.points.iter().map(|p| p[1] - self.od / 2.0)).fold(f64::MAX, f64::min);
        !self.boxes.is_empty() && path.iter().any(|p| p[1] - self.od / 2.0 < low - 0.5)
    }

    /// Straight pieces shorter than they may be. (None at all is well: two
    /// fittings welded to each other.)
    fn too_short(&self, path: &[V]) -> usize {
        let (Some(least), cut) = (self.least, cuts(path, self.bend)) else { return 0 };
        let rest = |i: usize| {
            let ends = if i == 0 { self.ends[0] } else { 0.0 } + if i + 2 == path.len() { self.ends[1] } else { 0.0 };
            dist(path[i], path[i + 1]) - cut[i] - cut[i + 1] - ends
        };
        (0..path.len() - 1).filter(|i| (if self.glued { f64::MIN } else { 0.05 }..least - 0.05).contains(&rest(*i))).count()
    }

    /// How bad a way is: what it runs into first, then its length and elbows.
    pub fn cost(&self, p: &[V]) -> (usize, f64) {
        let (into, own) = self.hits(p);
        let elbow = 4.0 * self.bend.square + self.od;
        let l: f64 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
        let more = (p.len().saturating_sub(2) + 2 * self.too_short(p)) as f64 * elbow;
        (2 * into.len() + self.under(p) as usize, l + more + 5.0 * own)
    }
}

/// Which way each leg goes, to know a way again when its ends have moved.
pub fn turns(path: &[V]) -> Vec<[i32; 3]> {
    path.windows(2).filter_map(|w| unit(sub(w[1], w[0]))).map(|u| u.map(|x| (x * 100.0).round() as i32)).collect()
}

/// Every square way through the points, best first.
pub fn ways(a: &Ask) -> Vec<Vec<V>> {
    let n = a.points.len();
    if n < 2 {
        return vec![];
    }
    let reach = |i: usize| a.stub.max(a.ends[i] + a.bend.square + a.least.unwrap_or(0.25 * a.od));
    // Square to the port it starts from, if that is turned.
    let axes = match a.out[0].or(a.out[1]).filter(|d| d.iter().all(|x| x.abs() < 0.9999)) {
        Some(u) => {
            let v = beside(u);
            [u, v, cross(u, v)]
        }
        None => [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };
    let mut nodes = a.points.clone();
    let (mut head, mut tail) = (vec![], vec![]);
    if let Some(d) = a.out[0] {
        head.push(nodes[0]);
        nodes[0] = add(nodes[0], d, reach(0));
    }
    if let Some(d) = a.out[1] {
        tail.push(nodes[n - 1]);
        nodes[n - 1] = add(nodes[n - 1], d, reach(1));
    }
    let round = 2.0 * a.bend.square + a.od.max(a.least.unwrap_or(0.0));
    let square = |from: V, to: V| -> Vec<Vec<V>> {
        let by = sub(to, from);
        let parts: Vec<V> = axes.iter().map(|x| add([0.0; 3], *x, dot(by, *x))).filter(|p| len(*p) > 1e-6).collect();
        let orders: &[&[usize]] = match parts.len() {
            0 | 1 => &[&[0]],
            2 => &[&[0, 1], &[1, 0]],
            _ => &[&[0, 1, 2], &[0, 2, 1], &[1, 0, 2], &[1, 2, 0], &[2, 0, 1], &[2, 1, 0]],
        };
        let walk = |o: &&[usize]| {
            let mut at = from;
            o.iter().filter_map(|i| parts.get(*i)).map(|p| { at = add(at, *p, 1.0); at }).collect()
        };
        orders.iter().map(walk).collect()
    };
    let sorted = |mut l: Vec<Vec<V>>| {
        l.sort_by_cached_key(|p| {
            let c = a.cost(p);
            (c.0, (c.1 * 1e3).round() as i64)
        });
        l
    };
    let sound = |p: &[V], whole: bool| -> Option<Vec<V>> {
        let p = corners(p)?;
        // (The last leg goes on yet.)
        let upto = if whole { p.len() } else { p.len().max(3) - 1 };
        let ok = short(&p[..upto], a.bend, [a.ends[0], if whole { a.ends[1] } else { 0.0 }]).is_none() && !crosses(&p, a.od);
        ok.then_some(p)
    };
    let mut found: Vec<Vec<V>> = vec![[head.clone(), vec![nodes[0]]].concat()];
    for w in nodes.windows(2) {
        let mut next: Vec<Vec<V>> = vec![];
        for p in &found {
            let mut take = |more: Vec<V>| {
                let all = [p.clone(), more].concat();
                if let Some(q) = sound(&all, false) {
                    next.push(q);
                }
            };
            square(w[0], w[1]).into_iter().for_each(&mut take);
            // Round about: aside first, by an elbow's width or past what is
            // in the way.
            let mut met: Vec<usize> = vec![];
            for way in square(w[0], w[1]) {
                for i in a.hits(&[vec![w[0]], way].concat()).0 {
                    if !met.contains(&i) {
                        met.push(i);
                    }
                }
            }
            met.truncate(8);
            for x in axes {
                let mut by = vec![-round, round];
                let along = |b: &Block| {
                    let ends = (0..8).map(|k| dot([0, 1, 2].map(|i| if k >> i & 1 == 0 { b.lo[i] } else { b.hi[i] }), x));
                    ends.fold((f64::MAX, f64::MIN), |(lo, hi), t| (lo.min(t), hi.max(t)))
                };
                let (at, room) = (dot(w[0], x), a.od / 2.0 + CLEAR);
                let each: Vec<(f64, f64)> = met.iter().map(|i| along(&a.boxes[*i])).collect();
                let all = each.iter().fold((f64::MAX, f64::MIN), |m, e| (m.0.min(e.0), m.1.max(e.1)));
                for (lo, hi) in each.into_iter().chain((met.len() > 1).then_some(all)) {
                    by.extend([lo - room - at, hi + room - at].into_iter().filter(|k| k.abs() > round));
                }
                for k in by {
                    let aside = add(w[0], x, k);
                    for rest in square(aside, w[1]) {
                        take([vec![aside], rest].concat());
                    }
                }
            }
        }
        let mut next = sorted(next);
        next.truncate(200);
        found = next;
    }
    let mut out: Vec<Vec<V>> = found.into_iter().filter_map(|p| sound(&[p, tail.clone()].concat(), true)).collect();
    // Two ports that face each other, however near.
    if n == 2 {
        let u = unit(sub(a.points[1], a.points[0]));
        let along = |d: Option<V>, way: f64| d.is_none_or(|d| u.is_some_and(|u| dot(d, u) * way > 1.0 - 1e-7));
        if along(a.out[0], 1.0) && along(a.out[1], -1.0) && dist(a.points[0], a.points[1]) > a.ends[0] + a.ends[1] {
            out.push(a.points.clone());
        }
    }
    let out = sorted(out);
    let mut kept: Vec<Vec<V>> = vec![];
    for p in out {
        if !kept.iter().any(|k| k.len() == p.len() && k.iter().zip(&p).all(|(a, b)| dist(*a, *b) < 1e-3)) {
            kept.push(p);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(a: V, da: V, b: V, db: V) -> Ask {
        Ask { points: vec![a, b], out: [Some(da), Some(db)], od: 60.3, bend: 76.0.into(), glued: false, ends: [45.0, 45.0], stub: 0.0, least: None, boxes: vec![] }
    }

    #[test]
    fn ports_that_face_up_are_joined_over_the_top() {
        let w = ways(&ask([0.0, 100.0, 0.0], [0.0, 1.0, 0.0], [900.0, 100.0, 0.0], [0.0, 1.0, 0.0]));
        assert_eq!(w[0].len(), 4, "{:?}", w[0]);
        assert!(w[0].iter().all(|p| p[1] >= 100.0) && w.len() > 3);
        assert_eq!((w[0][0], w[0][3]), ([0.0, 100.0, 0.0], [900.0, 100.0, 0.0]));
    }

    #[test]
    fn every_way_leaves_and_arrives_as_the_ports_face() {
        let cases = [
            ([0.0; 3], [1.0, 0.0, 0.0], [800.0, 500.0, 300.0], [0.0, 1.0, 0.0]),
            ([0.0; 3], [1.0, 0.0, 0.0], [-800.0, 0.0, 0.0], [-1.0, 0.0, 0.0]),
            ([0.0; 3], [1.0, 0.0, 0.0], [800.0, 0.0, 0.0], [1.0, 0.0, 0.0]),
            ([0.0; 3], [0.0, 0.0, -1.0], [0.0, 600.0, 0.0], [0.0, 0.0, 1.0]),
        ];
        for (a, da, b, db) in cases {
            let w = ways(&ask(a, da, b, db));
            assert!(!w.is_empty(), "{a:?} {b:?}");
            for p in &w {
                let n = p.len();
                assert!(dot(unit(sub(p[1], p[0])).unwrap(), da) > 0.9999, "{p:?}");
                assert!(dot(unit(sub(p[n - 2], p[n - 1])).unwrap(), db) > 0.9999, "{p:?}");
                assert!(short(p, 76.0, [45.0; 2]).is_none());
                assert!(p.windows(2).all(|w| (0..3).filter(|i| (w[0][*i] - w[1][*i]).abs() > 1e-6).count() == 1));
            }
        }
    }

    #[test]
    fn ports_in_line_need_no_elbow() {
        let w = ways(&ask([0.0; 3], [1.0, 0.0, 0.0], [120.0, 0.0, 0.0], [-1.0, 0.0, 0.0]));
        assert_eq!(w[0].len(), 2);
    }

    /// Round a block between the ports: not through it, nor under the floor.
    #[test]
    fn past_what_is_in_the_way() {
        let mut a = ask([0.0, 300.0, 0.0], [1.0, 0.0, 0.0], [2000.0, 300.0, 0.0], [-1.0, 0.0, 0.0]);
        let block = |name: &str, lo: V, hi: V, own: [bool; 2]| Block { name: name.into(), lo, hi, own };
        a.least = Some(50.0);
        a.boxes = vec![block("Block", [800.0, 0.0, -400.0], [1200.0, 900.0, 400.0], [false; 2]), block("Pump", [-500.0, 0.0, -200.0], [0.0, 500.0, 200.0], [true, false])];
        let w = ways(&a);
        assert!(a.hits(&w[0]).0.is_empty() && w[0].iter().all(|p| p[1] > 30.0), "{:?}", w[0]);
        assert!(w.iter().filter(|p| a.hits(p).0.is_empty()).count() >= 2, "both sides, or over it");
        // Straight through is still there to be chosen, last.
        assert!(w.iter().any(|p| p.len() == 2) && w[0].len() > 2);
        for p in &w {
            assert!(a.cost(p).0 > 0 || a.too_short(p) == 0 || a.cost(p) >= a.cost(&w[0]));
        }
        // No pieces of a few millimetres out of a port.
        a.boxes.clear();
        a.out[1] = Some([0.0, 1.0, 0.0]);
        let w = ways(&a);
        assert_eq!(a.too_short(&w[0]), 0, "{:?}", w[0]);
    }

    #[test]
    fn a_drain_is_led_down_and_meets_its_end() {
        let way = [[0.0, 500.0, 0.0], [0.0, 0.0, 0.0], [1000.0, 0.0, 0.0], [1000.0, 0.0, 2000.0]];
        let d = drain(&way, 0.01, None).unwrap();
        assert_eq!(d.iter().map(|p| p[1]).collect::<Vec<_>>(), [500.0, 0.0, -10.0, -30.0]);
        // Held at its height: the upright leg is shorter.
        let d = drain(&way, 0.01, Some(0.0)).unwrap();
        assert!(d.iter().map(|p| p[1]).zip([500.0, 30.0, 20.0, 0.0]).all(|(a, b)| (a - b).abs() < 1e-9), "{d:?}");
        // Nothing upright; or not enough of it, and it is not turned over.
        assert_eq!(drain(&way[1..], 0.01, Some(0.0)).unwrap_err(), Stiff { lower: 30.0 });
        assert!(drain(&way, 0.2, Some(0.0)).is_err());
        assert!((drain(&way[1..], 0.01, Some(-29.6)).unwrap()[2][1] + 29.6).abs() < 1e-9);
    }

    #[test]
    fn turning() {
        let v = turned([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 90.0);
        assert!(dist(v, [0.0, 0.0, 1.0]) < 1e-12);
    }
}
