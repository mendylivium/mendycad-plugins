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

/// How much of its legs the elbow at each point takes.
pub fn cuts(path: &[V], radius: f64) -> Vec<f64> {
    (0..path.len())
        .map(|i| {
            if i == 0 || i + 1 == path.len() {
                return 0.0;
            }
            let (Some(u), Some(v)) = (unit(sub(path[i], path[i - 1])), unit(sub(path[i + 1], path[i]))) else { return 0.0 };
            radius * (dot(u, v).clamp(-1.0, 1.0).acos() / 2.0).tan()
        })
        .collect()
}

/// The first leg too short for its elbows, and what they need.
pub fn short(path: &[V], radius: f64, ends: [f64; 2]) -> Option<usize> {
    let cut = cuts(path, radius);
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
    pub radius: f64,
    /// What a flange takes at each end.
    pub ends: [f64; 2],
    /// At least this much straight out of a port.
    pub stub: f64,
}

/// Every square way through the points, best first.
pub fn ways(a: &Ask) -> Vec<Vec<V>> {
    let n = a.points.len();
    if n < 2 {
        return vec![];
    }
    let reach = |i: usize| a.stub.max(a.ends[i] + a.radius + 0.25 * a.od);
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
    let round = 2.0 * a.radius + a.od;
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
    let weigh = |p: &[V]| -> f64 {
        let l: f64 = p.windows(2).map(|w| dist(w[0], w[1])).sum();
        l + (p.len().saturating_sub(2)) as f64 * (4.0 * a.radius + a.od)
    };
    let sound = |p: &[V], whole: bool| -> Option<Vec<V>> {
        let p = corners(p)?;
        // (The last leg goes on yet.)
        let upto = if whole { p.len() } else { p.len().max(3) - 1 };
        let ok = short(&p[..upto], a.radius, [a.ends[0], if whole { a.ends[1] } else { 0.0 }]).is_none() && !crosses(&p, a.od);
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
            // Round about: aside first.
            for x in axes {
                for k in [-round, round] {
                    let aside = add(w[0], x, k);
                    for rest in square(aside, w[1]) {
                        take([vec![aside], rest].concat());
                    }
                }
            }
        }
        next.sort_by(|p, q| weigh(p).total_cmp(&weigh(q)));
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
    out.sort_by(|p, q| weigh(p).total_cmp(&weigh(q)));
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
        Ask { points: vec![a, b], out: [Some(da), Some(db)], od: 60.3, radius: 76.0, ends: [45.0, 45.0], stub: 0.0 }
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

    #[test]
    fn turning() {
        let v = turned([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 90.0);
        assert!(dist(v, [0.0, 0.0, 1.0]) < 1e-12);
    }
}
