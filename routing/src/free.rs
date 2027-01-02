//! A click on a part that has ports, but not on one of them, takes one: the
//! free port from which the way is the shortest, with the fewest elbows.
//! Which it was is kept with the feature, so that it stays when the part is
//! moved or something else in the route is changed.

use crate::path::dist;
use crate::{Around, V, route_in, vector};
use serde_json::{Value, json};

/// The most pairs of ports that are tried.
const TRIES: usize = 24;

/// The inputs with ports in place of the points that are only on a part;
/// what to keep of that; and what to tell.
pub struct Taken {
    pub inputs: Value,
    pub kept: Value,
    pub notes: Vec<String>,
}

struct Free {
    /// As it is when the port itself is picked.
    spot: Value,
    at: V,
    name: String,
}

type Used = Vec<(u64, String)>;

/// The ports that other features of this plugin go to.
fn used(request: &Value, own: Option<u64>) -> Used {
    let mut all = vec![];
    for f in request["features"].as_array().into_iter().flatten() {
        if f["suppressed"] == true || own.is_some() && f["id"].as_u64() == own {
            continue;
        }
        // (Those a click on a part led to are in its data.)
        let picked = ["points", "at"].into_iter().flat_map(|k| f["inputs"][k].as_array().into_iter().flatten()).map(|p| &p["on"]);
        for on in picked.chain(f["data"]["ends"].as_array().into_iter().flatten()) {
            if let (Some(id), Some(p)) = (on["id"].as_u64(), on["port"].as_str()) {
                all.push((id, p.to_string()));
            }
        }
    }
    all
}

fn component(request: &Value, id: u64) -> Option<&Value> {
    request["model"]["components"].as_array()?.iter().find(|c| c["id"].as_u64() == Some(id))
}

fn spot(c: &Value, p: &Value) -> Option<Free> {
    let name = p["name"].as_str()?.to_string();
    let port = json!({"name": name, "size": p["size"], "kind": p["kind"], "depth": p["depth"]});
    let spot = json!({"kind": "port", "point": p["point"], "direction": p["direction"], "component": c["name"], "on": {"id": c["id"], "port": name}, "port": port});
    Some(Free { spot, at: vector(&p["point"])?, name })
}

/// The component whose free port is meant by this point. (The rim of a
/// round edge on equipment is a place of its own: a nozzle without a port.)
fn meant<'a>(request: &'a Value, p: &Value, own: Option<u64>) -> Option<&'a Value> {
    if p["port"].is_object() {
        return None;
    }
    let c = component(request, p["on"]["id"].as_u64()?)?;
    let ours = c["tag"].is_string();
    let mine = own.is_some() && c["feature"].as_u64() == own;
    let has = c["ports"].as_array().is_some_and(|l| !l.is_empty());
    (has && !mine && (ours || p["kind"] != "center")).then_some(c)
}

/// The same click as the one kept?
fn same(kept: &Value, p: &Value) -> bool {
    kept["id"].is_u64() && kept["id"] == p["on"]["id"] && vector(&kept["from"]).zip(vector(&p["on"]["point"])).is_some_and(|(a, b)| dist(a, b) < 1e-3)
}

/// The points that a port was found for, for Mendy to keep and to show in
/// place of the click: null where the point is as it was picked.
pub fn found(picked: &Value, now: &Value, key: &str) -> Value {
    let on = |p: &Value| json!({"on": {"id": p["on"]["id"], "port": p["on"]["port"]}});
    let both = picked[key].as_array().into_iter().flatten().zip(now[key].as_array().into_iter().flatten());
    both.map(|(p, q)| if p["on"]["port"] != q["on"]["port"] { on(q) } else { Value::Null }).collect()
}

/// The points `which` of the input `key`, each a port now if it was only on
/// a part with ports.
pub fn take(request: &Value, i: &Value, own: Option<u64>, data: &Value, key: &str, around: &Around) -> Taken {
    let mut out = Taken { inputs: i.clone(), kept: Value::Null, notes: vec![] };
    let list = i[key].as_array().cloned().unwrap_or_default();
    let which: Vec<usize> = match list.len() {
        0 => return out,
        1 => vec![0],
        n => vec![0, n - 1],
    };
    let used = used(request, own);
    let mut ends = vec![Value::Null; which.len()];
    // What may stand at each end: the point itself, or the free ports.
    let mut may: Vec<Vec<Free>> = vec![];
    let mut asked = vec![];
    for (e, n) in which.iter().enumerate() {
        let p = &list[*n];
        let Some(c) = meant(request, p, own) else {
            may.push(vec![]);
            continue;
        };
        let id = c["id"].as_u64().unwrap_or(0);
        let here = vector(&p["point"]).unwrap_or([0.0; 3]);
        let all = c["ports"].as_array().into_iter().flatten().filter_map(|q| spot(c, q));
        // Not one that another route goes to, nor the other end of this one.
        let other = &list[which[which.len() - 1 - e]];
        let taken = |f: &Free| used.iter().any(|u| u.0 == id && u.1 == f.name) || which.len() > 1 && other["on"]["id"] == p["on"]["id"] && other["on"]["port"] == f.name.as_str();
        let mut free: Vec<Free> = all.filter(|f| !taken(f)).collect();
        free.sort_by(|a, b| dist(a.at, here).total_cmp(&dist(b.at, here)));
        let before = data["ends"].as_array().into_iter().flatten().find(|k| same(k, p)).and_then(|k| free.iter().position(|f| k["port"] == f.name.as_str()));
        match before {
            Some(k) => free = vec![free.swap_remove(k)],
            None if free.is_empty() => out.notes.push(format!("Warning: {} has no free port", c["name"].as_str().unwrap_or("the part"))),
            None => asked.push(e),
        }
        may.push(free);
    }
    // Each with each; the nearest first where there are many.
    let count = |e: usize| may.get(e).map_or(1, |l| l.len().max(1));
    let mut pairs: Vec<(usize, usize)> = (0..count(0)).flat_map(|a| (0..count(1)).map(move |b| (a, b))).collect();
    pairs.sort_by_key(|p| p.0 + p.1);
    let put = |pair: (usize, usize)| {
        let mut v = i.clone();
        for (e, k) in [pair.0, pair.1].into_iter().enumerate().take(may.len()) {
            if let Some(f) = may[e].get(k) {
                v[key][which[e]] = f.spot.clone();
            }
        }
        v
    };
    let one = |pair: (usize, usize)| match (may[0].get(pair.0), may.get(1).and_then(|l| l.get(pair.1))) {
        (Some(a), Some(b)) => a.spot["on"] == b.spot["on"],
        _ => false,
    };
    pairs.retain(|p| !one(*p));
    pairs.truncate(TRIES);
    let mut best = pairs.first().copied().unwrap_or((0, 0));
    if key == "points" && pairs.len() > 1 {
        let cost = |pair: (usize, usize)| {
            let mut v = put(pair);
            (v["valves"], v["tees"], v["flanged"], v["solution"], v["bolts"]) = (json!([]), json!([]), json!([]), json!(1), json!(false));
            let r = route_in(&v, &Around { boxes: around.boxes.clone(), ..Default::default() }).ok()?;
            Some((r.warnings(), r.effort()))
        };
        let all = pairs.iter().filter_map(|p| Some((cost(*p)?, *p)));
        if let Some(b) = all.min_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1))) {
            best = b.1;
        }
    }
    out.inputs = put(best);
    for (e, k) in [best.0, best.1].into_iter().enumerate().take(may.len()) {
        let (Some(f), p) = (may[e].get(k), &list[which[e]]) else { continue };
        ends[e] = json!({"id": p["on"]["id"], "from": p["on"]["point"], "port": f.name});
        if asked.contains(&e) {
            let end = if may.len() < 2 { "It is on" } else if e == 0 { "The start is on" } else { "The end is on" };
            out.notes.push(format!("{end} the port {} of {}", f.name, f.spot["component"].as_str().unwrap_or("the part")));
        }
    }
    if ends.iter().any(|e| !e.is_null()) {
        out.kept = ends.into();
    }
    out
}
