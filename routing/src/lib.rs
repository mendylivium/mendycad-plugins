//! Routing: pipes with elbows, flanges, valves and tees between the ports
//! of an assembly, as features that follow what they are connected to.
//!
//! `answer` is the whole of it: Mendy's request in, the answer out.

pub mod parts;
pub mod path;
pub mod sizes;
mod free;
mod glue;
mod words;

use parts::{Joint, Kind, Part, Placed, Valve, round, side};
use path::{V, add, cuts, dist, dot, sub, unit};
use serde_json::{Value, json};
use sizes::{Pipe, SIZES, Standard};

pub fn answer(request: &Value, ask: &mut dyn FnMut(Value) -> Value) -> Value {
    let i = &request["inputs"];
    if let Some(k) = request["keep_dir"].as_str() {
        let _ = sizes::KEEP.set(k.into());
    }
    let done = match request["command"].as_str().unwrap_or_default() {
        "route" => route_of(request).map(|(r, ends, ports)| {
            let mut e = edit(request, &r.pieces, r.told());
            e["edit"]["data"] = r.data.clone();
            e["edit"]["data"]["ends"] = ends;
            network(request, &mut e);
            // Where the points of valves and tees are now.
            for k in ["valves", "tees", "flanged", "saddles"] {
                e["edit"]["inputs"][k] = r.data[k].as_array().into_iter().flatten().map(|m| m["now"].clone()).collect();
            }
            e["edit"]["inputs"]["points"] = ports;
            e
        }),
        "fitting" => {
            let t = free::take(request, i, request["feature"]["id"].as_u64(), &request["data"], "at", &Around::default());
            fitting(&t.inputs).map(|(p, told)| {
                let notes = t.notes.into_iter().chain(codes(&p, standard(&t.inputs)));
                let mut e = edit(request, &p, notes.fold(words::name(&told, text(request, "language")), |a, n| format!("{a}. {n}")));
                e["edit"]["data"] = json!({"ends": t.kept});
                e["edit"]["inputs"]["at"] = free::found(i, &t.inputs, "at");
                network(request, &mut e);
                e
            })
        }
        "equipment" => equipment(request),
        "check" => check(request, ask),
        "cutlist" => cut_list(request),
        "range" => own_range(),
        "list" => Ok(panel(request)),
        c => Err(format!("There is no command {c}.")),
    };
    done.unwrap_or_else(|e| json!({ "error": e }))
}

/// The route that is asked for, and what is kept of the ports it took.
fn route_of(request: &Value) -> Result<(Route, Value, Value), String> {
    let around = Around::of(request);
    let t = free::take(request, &request["inputs"], request["feature"]["id"].as_u64(), &request["data"], "points", &around);
    let mut r = route_in(&t.inputs, &around)?;
    r.notes.extend(t.notes);
    r.notes.extend(codes(&r.pieces, r.pipe.standard));
    let ports = free::found(&request["inputs"], &t.inputs, "points");
    Ok((r, t.kept, ports))
}

fn edit(request: &Value, pieces: &[Placed], told: String) -> Value {
    let (language, group) = (text(request, "language"), group(request));
    json!({"ok": true, "message": told, "edit": {"steps": pieces.iter().map(|p| p.step(language, group)).collect::<Vec<_>>()}})
}

/// The network the parts go into. None: it is not said, and a group the
/// user put them in by hand stays; empty, once it was said: none again.
fn group(request: &Value) -> Option<&str> {
    let now = text(&request["inputs"], "network").trim();
    (!now.is_empty() || !text(&request["data"], "network").is_empty()).then_some(now)
}

fn network(request: &Value, e: &mut Value) {
    e["edit"]["data"]["network"] = json!(text(&request["inputs"], "network").trim());
}

/// What is to be told of the shop's codes, if the user has given any.
fn codes(pieces: &[Placed], standard: Standard) -> Vec<String> {
    let Some(list) = sizes::all(standard).ok().filter(|l| sizes::coded(l)) else { return vec![] };
    let mut none: Vec<&str> = pieces.iter().filter(|p| p.part.code == Some("")).map(|p| article(&p.part.name)).collect();
    none.sort();
    none.dedup();
    let mut out: Vec<String> = sizes::doubled(list).into_iter().map(|d| format!("Warning: {d}")).collect();
    if !none.is_empty() {
        out.push(format!("Warning: no reference in the range for {}", none.join(", ")));
    }
    out
}

/// A pipe is one article in every length.
fn article(name: &str) -> &str {
    if name.starts_with("Pipe ") { name.split(" L").next().unwrap_or(name) } else { name }
}

/// The range file of the user, made if it is not there yet.
fn own_range() -> Result<Value, String> {
    let file = sizes::own_range().ok_or("Mendy CAD 0.21.8 or later is needed for a range file of your own.")?;
    let bad = |e: std::io::Error| format!("{} could not be written: {e}", file.display());
    if !file.is_file() {
        std::fs::create_dir_all(file.parent().unwrap_or(&file)).map_err(bad)?;
        std::fs::write(&file, sizes::RANGE).map_err(bad)?;
    }
    let state = match sizes::all(Standard::Pvc(16)) {
        Err(e) => return Err(format!("{e}\nDelete the file to start again from the one that came with Routing.")),
        Ok(l) => sizes::doubled(l).iter().map(|d| format!("\nWarning: {d}.")).collect::<String>(),
    };
    Ok(json!({"ok": true, "message": format!("The PVC-U range, yours to change: the references of your shop, and the measures of the maker. Updates of Routing leave it alone. Routes read it the next time they are made.{state}"), "files": [file]}))
}

fn vector(v: &Value) -> Option<V> {
    let a = v.as_array().filter(|a| a.len() == 3)?;
    Some([a[0].as_f64()?, a[1].as_f64()?, a[2].as_f64()?])
}

/// A point picked: where, which way out, and the port it is on.
#[derive(Clone, Debug)]
struct Spot {
    at: V,
    out: Option<V>,
    size: Option<String>,
    flanged: bool,
    port: bool,
    /// A pipe goes into it, and it is at the stop.
    socket: bool,
    /// The component it is on.
    on: Option<u64>,
    /// How far a pipe goes into the port.
    depth: f64,
    /// How thick the flange is, where the port says so.
    thick: Option<f64>,
    diameter: Option<f64>,
    /// What was dropped here from the library: the inputs of that item.
    item: Value,
}

impl Spot {
    /// What a gasket takes between a flange here and the one that is put to
    /// it.
    fn gap(&self, gasket: f64) -> f64 {
        if self.port && self.flanged { gasket } else { 0.0 }
    }
}

fn spots(v: &Value) -> Vec<Spot> {
    let one = |p: &Value| {
        let port = &p["port"];
        let depth = port["depth"].as_f64().filter(|d| *d > 0.0);
        Some(Spot {
            at: vector(&p["point"])?,
            out: vector(&p["direction"]).and_then(unit),
            size: port["size"].as_str().filter(|s| !s.is_empty()).map(String::from),
            flanged: port["kind"] == "flange",
            port: port.is_object(),
            socket: port["kind"] == "socket",
            on: p["on"]["id"].as_u64(),
            depth: depth.filter(|_| port["kind"] != "flange").unwrap_or(0.0),
            thick: depth.filter(|_| port["kind"] == "flange"),
            diameter: p["radius"].as_f64().map(|r| 2.0 * r),
            item: p["item"]["inputs"].clone(),
        })
    };
    v.as_array().map(|a| a.iter().filter_map(one).collect()).unwrap_or_default()
}

fn text<'a>(i: &'a Value, id: &str) -> &'a str {
    i[id].as_str().unwrap_or_default()
}

fn standard(i: &Value) -> Standard {
    match text(i, "standard") {
        s if s.contains("PVC") => Standard::Pvc(if s.contains("PN10") { 10 } else { 16 }),
        s if s.contains("80") => Standard::Asme(80),
        s if s.contains("ASME") => Standard::Asme(40),
        _ => Standard::Iso,
    }
}

/// "DN50 (2 in)" and "DN50" are one; so is the pipe thread "G 2".
fn sized(name: &str, standard: Standard) -> Option<Pipe> {
    let thread = || Pipe::of(&format!("NPS {}", name.strip_prefix("G ")?), standard);
    Pipe::of(name, standard).or_else(|| Pipe::of(name.split(" (").next()?, standard)).or_else(thread)
}

/// The size a port says it has: of a flange, that of the adapter for it.
fn named(s: &Spot, standard: Standard) -> Option<Pipe> {
    let n = s.size.as_deref()?;
    sized(n, standard).or_else(|| Pipe::to_flange(n, standard).filter(|_| s.flanged))
}

/// The size of the pipe that was chosen, by the name it has in the standard.
fn chosen(i: &Value, standard: Standard) -> Option<Pipe> {
    let own = if matches!(standard, Standard::Pvc(_)) { sized(text(i, "glued_size"), standard) } else { None };
    own.or_else(|| sized(text(i, "size"), standard))
}

/// The size of a port, or of the round edge that was picked instead.
fn size_of(s: &Spot, standard: Standard) -> Option<Pipe> {
    let near = |d: f64| sizes::all(standard).ok()?.iter().map(|s| Pipe { size: s, standard }).find(|p| p.wall() > 0.0 && (p.od() - d).abs() < 0.7 || (p.bore() - d).abs() < 0.7);
    named(s, standard).or_else(|| s.diameter.and_then(near))
}

/// What goes between two flanges.
fn joint(i: &Value) -> Joint {
    Joint {
        gasket: i["gasket"].as_f64().unwrap_or(0.0).clamp(0.0, 50.0),
        bolts: i["bolts"].as_bool().unwrap_or(true),
        apart: text(i, "bolt_rows").starts_with("Bolts,"),
        // (Automatic, or of a route from before they could be chosen.)
        size: text(i, "bolt_size").strip_prefix('M').and_then(|d| d.parse().ok()),
        long: parts::Long::read(text(i, "bolt_length")),
        grade: parts::Grade::read(text(i, "bolt_material")),
    }
}

/// A joint of two flanges: its gasket and bolts, on the face at `at`, the
/// other flange further along `u`. Of the two thicknesses the first is that
/// of the flange whose face this is; `heads` of the bolts are on the other.
fn join(out: &mut Vec<Placed>, tag: &str, pipe: &Pipe, j: Joint, (at, u, up): (V, V, V), thick: [Option<f64>; 2], heads: bool) -> Result<(), String> {
    if j.gasket > 0.0 {
        out.push(Placed::new(format!("{tag}gasket"), parts::gasket(pipe, j.gasket), at, u, up));
    }
    if j.bolts {
        let (at, u, thick) = if heads { (add(at, u, j.gasket), u.map(|x| -x), [thick[1], thick[0]]) } else { (at, u, thick) };
        let of = |e: String| match tag.find(|c: char| c.is_ascii_digit()) {
            _ if ["start", "end"].contains(&tag) => format!("At the {tag}: {e}"),
            Some(k) => format!("{} {}: {e}", if tag.starts_with("valve") { "Valve" } else { "Flanged joint" }, tag[k..].trim_end_matches(char::is_alphabetic)),
            None => e,
        };
        out.extend(parts::bolts(pipe, thick, &j).map_err(of)?.into_iter().map(|(what, part)| Placed::new(format!("{tag}{what}"), part, at, u, up)));
    }
    Ok(())
}

fn flange_kind(name: &str, flanged: bool) -> Option<Kind> {
    match name {
        n if n.starts_with("Weld") => Some(Kind::WeldNeck),
        n if n.starts_with("Slip") => Some(Kind::SlipOn),
        "None" => None,
        _ => flanged.then_some(Kind::WeldNeck),
    }
}

/// Whether what was dropped on a pipe from the library goes in it: the pipe
/// gives the size, and says so where that is another.
fn goes_in(item: &Value, what: &str, pipe: &Pipe, notes: &mut Vec<String>) -> Result<(), String> {
    if !item.is_object() {
        return Ok(());
    }
    let glued = item["glued_type"].is_string();
    let name = if glued { text(item, "glued_type") } else { text(item, "type") };
    if glued != pipe.glue().is_some() {
        let (is, of) = if glued { ("glued pipe", "steel") } else { ("steel pipe", "PVC-U") };
        return Err(format!("{what}: this {} is for {is}, and the route is {of}. Take one for {of} from the library.", name.to_lowercase()));
    }
    let size = text(item, if glued { "glued_size" } else { "size" });
    if sized(size, pipe.standard).is_none_or(|p| p.size.dn != pipe.size.dn) {
        notes.push(format!("Warning: {what} is made in the size of the pipe, {}, not in {}", pipe.label(), size.split(" (").next().unwrap_or(size)));
    }
    Ok(())
}

/// The angle of each of several: its own from a list like "0, 90, -45", or
/// the one for all where that has none.
fn angles(i: &Value, own: &str, all: &str, n: usize) -> Result<Vec<f64>, String> {
    let all = i[all].as_f64().unwrap_or(0.0);
    let list = match &i[own] {
        Value::Array(a) => a.iter().map(|v| v.as_f64().map(Some).ok_or(())).collect::<Result<Vec<_>, _>>(),
        // (An empty place between two commas is the one for all.)
        v => match v.as_str().unwrap_or_default().trim() {
            "" => Ok(vec![]),
            t => t.split([',', ';']).map(|x| x.trim().trim_end_matches('°').trim()).map(|x| if x.is_empty() { Ok(None) } else { x.parse::<f64>().map(Some).map_err(|_| ()) }).collect(),
        },
    };
    let list = list.ok().filter(|l| l.iter().flatten().all(|a| a.is_finite())).ok_or("The angles are numbers with commas between them, one for each, as 0, 90, -45.")?;
    if list.len() > n {
        return Err(format!("There are {} angles for {n}: give one for each.", list.len()));
    }
    Ok((0..n).map(|k| list.get(k).copied().flatten().unwrap_or(all)).collect())
}

/// "#2f7fd6"
fn rgb(v: &Value) -> Option<V> {
    let h = v.as_str()?.strip_prefix('#').filter(|h| h.len() == 6 && h.is_ascii())?;
    let part = |k: usize| u8::from_str_radix(&h[2 * k..2 * k + 2], 16).ok().map(|x| round(f64::from(x) / 255.0));
    Some([part(0)?, part(1)?, part(2)?])
}

/// What a route is made in: the rest of the assembly, and what was kept with
/// the route the last time.
#[derive(Default)]
pub struct Around {
    boxes: Vec<(u64, String, V, V)>,
    kept: Value,
    /// As it was made, for lists: nothing is looked for again.
    as_made: bool,
}

impl Around {
    fn of(request: &Value) -> Around {
        let own = request["feature"]["id"].as_u64();
        let mut boxes = vec![];
        for c in request["model"]["components"].as_array().into_iter().flatten() {
            // Not what the route itself is made of; bolts are within flanges.
            let mine = own.is_some() && c["feature"].as_u64() == own;
            if mine || c["hidden"] == true || c["tag"].as_str().is_some_and(parts::in_joint) {
                continue;
            }
            for b in c["boxes"].as_array().into_iter().flatten() {
                if let (Some(lo), Some(hi)) = (vector(&b[0]), vector(&b[1])) {
                    boxes.push((c["id"].as_u64().unwrap_or(0), c["name"].as_str().unwrap_or("a component").to_string(), lo, hi));
                }
            }
        }
        Around { boxes, kept: request["data"].clone(), as_made: false }
    }
}

/// Where a valve or a tee is on the route: how far from the port or elbow
/// before it, counted from the end it is nearer to. So it goes along when
/// that end is moved.
fn mark(path: &[V], at: V, picked: V) -> Value {
    let legs: Vec<f64> = path.windows(2).map(|w| dist(w[0], w[1])).collect();
    let on = |k: usize| {
        let u = unit(sub(path[k + 1], path[k])).unwrap_or([0.0; 3]);
        let t = dot(sub(at, path[k]), u).clamp(0.0, legs[k]);
        (k, t, dist(add(path[k], u, t), at))
    };
    let Some((k, t, _)) = (0..legs.len()).map(on).min_by(|a, b| a.2.total_cmp(&b.2)) else { return Value::Null };
    let before: f64 = legs[..k].iter().sum::<f64>() + t;
    let back = before > legs.iter().sum::<f64>() / 2.0;
    let (leg, along) = if back { (legs.len() - 1 - k, legs[k] - t) } else { (k, t) };
    json!({"picked": picked, "now": add(path[k], unit(sub(path[k + 1], path[k])).unwrap_or([0.0; 3]), t), "end": back, "leg": leg, "along": along})
}

/// Where that is now.
fn marked(path: &[V], m: &Value) -> Option<V> {
    let back = m["end"].as_bool()?;
    let (leg, along) = (m["leg"].as_u64()? as usize, m["along"].as_f64()?);
    let p: Vec<V> = if back { path.iter().rev().copied().collect() } else { path.to_vec() };
    let leg = leg.min(p.len().checked_sub(2)?);
    let u = unit(sub(p[leg + 1], p[leg]))?;
    Some(add(p[leg], u, along.min(dist(p[leg], p[leg + 1]))))
}

/// The points of an input on this path: those put there before keep their
/// distance; and what to keep of them.
fn placed_on(path: &[V], points: Vec<Spot>, kept: &Value) -> (Vec<V>, Value) {
    let mut marks = vec![];
    let at = points.iter().map(|s| {
        let old = kept.as_array().into_iter().flatten().find(|m| ["picked", "now"].iter().any(|k| vector(&m[*k]).is_some_and(|p| dist(p, s.at) < 1e-3)));
        let at = old.and_then(|m| marked(path, m));
        marks.push(match (old, at) {
            (Some(m), Some(at)) => {
                let mut m = m.clone();
                (m["picked"], m["now"]) = (json!(s.at), json!(at));
                m
            }
            _ => mark(path, s.at, s.at),
        });
        at.unwrap_or(s.at)
    });
    let at = at.collect();
    (at, marks.into())
}

/// The sizes there are, for the user; and where the others may be.
fn known(standard: Standard, port: &str) -> String {
    match sizes::all(standard) {
        Ok(l) if matches!(standard, Standard::Pvc(_)) => format!("{} to {} in PVC-U, and the flanges that go with them", l[0].dn, l[l.len() - 1].dn),
        _ if Pipe::of(port, Standard::Pvc(16)).is_some() => "DN15 to DN200, or NPS 1/2 to 8, in steel. Is it a glued pipe? Then choose the Standard PVC-U".into(),
        _ => "DN15 to DN200, or NPS 1/2 to 8".into(),
    }
}

/// The size a port has that is not one of these.
fn strange(s: &Spot, standard: Standard) -> Option<&str> {
    s.size.as_deref().filter(|_| named(s, standard).is_none())
}

pub struct Route {
    pub pipe: Pipe,
    pub pieces: Vec<Placed>,
    /// Which way of how many was taken.
    pub way: Option<(usize, usize)>,
    pub notes: Vec<String>,
    /// What is kept with the feature.
    pub data: Value,
}

impl Route {
    pub fn length(&self) -> f64 {
        self.pieces.iter().filter_map(|p| p.cut).map(|c| c.0).sum()
    }

    fn warnings(&self) -> usize {
        self.notes.iter().filter(|n| n.starts_with("Warning")).count()
    }

    /// How far it goes, an elbow counted as a piece of the way.
    fn effort(&self) -> f64 {
        let path: Vec<V> = self.data["path"].as_array().into_iter().flatten().filter_map(vector).collect();
        path.windows(2).map(|w| dist(w[0], w[1])).sum::<f64>() + path.len().saturating_sub(2) as f64 * (6.0 * self.pipe.od()) + self.pieces.iter().filter(|p| p.part.name.contains("educ")).count() as f64 * 3.0 * self.pipe.od()
    }

    fn told(&self) -> String {
        let elbows = self.pieces.iter().filter(|p| p.tag.starts_with("elbow")).count();
        let mut t = format!("{} mm of {}, {elbows} elbow{}", round((self.length() * 10.0).round() / 10.0), self.pipe.full(), if elbows == 1 { "" } else { "s" });
        if let Some((k, n)) = self.way.filter(|w| w.1 > 1) {
            t += &format!(". Solution {k} of {n}");
        }
        for n in &self.notes {
            t += &format!(". {n}");
        }
        t
    }
}

/// What stands at an end of the route, from the point inwards: a flange,
/// and a reducer when the port is of another size.
fn end_pieces(spot: &Spot, last: bool, kind: Option<Kind>, pipe: &Pipe, reduce: bool, gasket: f64) -> (Vec<(Part, bool, f64)>, f64) {
    let own = size_of(spot, pipe.standard).filter(|p| reduce && p.size.dn != pipe.size.dn).unwrap_or(*pipe);
    let mut out = vec![];
    let mut at = if kind.is_none() { -spot.depth } else { spot.gap(gasket) };
    if let Some(k) = kind {
        let mut f = parts::flange(&own, k);
        // The inner end is welded to the pipe; the face is free or bolted.
        f.ports.retain(|p| p.name == "face" && !spot.port);
        let l = f.length;
        out.push((f, false, at));
        at += l;
    }
    if own.size.dn != pipe.size.dn {
        let (large, small) = if own.od() > pipe.od() { (own, *pipe) } else { (*pipe, own) };
        let mut r = parts::reducer(&large, &small);
        r.ports.clear();
        let l = r.length;
        // Its large end is at the origin.
        out.push((r, own.od() < pipe.od(), at));
        at += l;
    }
    for (p, ..) in &mut out {
        for q in &mut p.ports {
            q.name = if last { "end" } else { "start" };
        }
    }
    (out, at)
}

/// Something in the line of a leg: how much of it on each side it takes.
struct Inline {
    at: f64,
    half: f64,
    /// How far what is round the pipe reaches from the middle, where no
    /// clamp can go; and whether the pipes end in it without a weld gap.
    reach: f64,
    bare: bool,
    what: String,
    make: Box<dyn Fn(V, V) -> Result<Vec<Placed>, String>>,
}

#[cfg(test)]
pub fn route(i: &Value) -> Result<Route, String> {
    route_in(i, &Around::default())
}

pub fn route_in(i: &Value, around: &Around) -> Result<Route, String> {
    let standard = standard(i);
    let all = sizes::all(standard)?;
    let points = spots(&i["points"]);
    if points.len() < 2 {
        return Err("Pick two points or more: the port the route starts at, and the one it goes to.".into());
    }
    let mut notes = vec![];
    // A size that is not known is told, not made another in silence.
    let chosen = chosen(i, standard);
    for (s, which) in [(&points[0], "start"), (&points[points.len() - 1], "end")] {
        match (strange(s, standard), chosen) {
            (Some(n), None) => return Err(format!("The port at the {which} has the size \"{n}\", which is not one Routing has ({}). Choose the Size of the pipe yourself, or give the port one of these sizes.", known(standard, n))),
            (Some(n), Some(p)) => notes.push(format!("Warning: the port at the {which} is {n}, which is not a size Routing has. Check how the {} pipe joins it", p.size.dn)),
            _ => {}
        }
        if let (None, Some(d), None) = (chosen, s.diameter.filter(|_| s.size.is_none()), size_of(s, standard)) {
            notes.push(format!("Warning: the round edge at the {which} is {} mm across, which is no size of this standard. Choose the Size of the pipe", round((d * 100.0).round() / 100.0)));
        }
    }
    let pipe = chosen
        .or_else(|| points.first().and_then(|s| size_of(s, standard)))
        .or_else(|| points.last().and_then(|s| size_of(s, standard)))
        .or_else(|| sized("DN50", standard).or_else(|| all.iter().find_map(|s| Pipe::of(s.dn, standard).filter(|p| p.od() > 49.0))))
        .ok_or("This size is not known.")?;
    let glued = pipe.glue();
    if let (Some(_), Some((which, n))) = (glued, [("start", &points[0]), ("end", &points[points.len() - 1])].into_iter().find_map(|(w, s)| Some((w, s.size.as_deref().filter(|n| s.flanged && s.port && Pipe::to_flange(n, standard).is_none())?)))) {
        return Err(format!("The port at the {which} is a flange {n}, and no flange adapter for it is in ranges/pvc-u.json."));
    }
    let radius = match text(i, "bend") {
        _ if glued.is_some() => pipe.size.long,
        b if b.starts_with("Short") => pipe.size.short,
        b if b.starts_with("Custom") => i["radius"].as_f64().unwrap_or(0.0).max(pipe.od() / 2.0 + 0.5),
        _ => pipe.size.long,
    };
    let bend = path::Bend { square: radius, half: glued.map(|g| g.elbow45.stop) };
    // Glued pipes go up to the stops; between two of them is only the rib of
    // a coupling.
    let gap = if glued.is_some() { 0.0 } else { i["gap"].as_f64().unwrap_or(0.0).max(0.0) };
    let seam = glued.map_or(gap, |g| g.rib);
    let stock = i["stock"].as_f64().unwrap_or(0.0).max(0.0);
    // Pipes with a socket go into each other. (A route from before there
    // were any keeps its couplings until it is edited.)
    let belled = glued.is_some() && text(i, "joints").starts_with("Socket");
    let (bell, flared) = (glued.filter(|_| belled).map_or(0.0, |g| g.socket), if belled { parts::glued::flared(&pipe) } else { 0.0 });
    if stock > 0.0 && stock < 100.0f64.max(2.0 * glue::between(&pipe)).max(3.0 * flared) {
        return Err("The stock length is too short for this pipe. Give more, or 0 for pipes in one piece.".into());
    }
    let reduce = i["reducers"].as_bool().unwrap_or(true);
    let joint = joint(i);
    let (first, last) = (&points[0], &points[points.len() - 1]);
    let kinds = [flange_kind(text(i, "start"), first.flanged), flange_kind(text(i, "end"), last.flanged)];
    // (Glued pipes have one kind of flange.)
    let adapter = [("glued_start", first), ("glued_end", last)].map(|(k, s)| if text(i, k).starts_with("Flange") { true } else { text(i, k) != "None" && s.flanged });
    let ends = if glued.is_some() {
        [glue::end_pieces(first, false, adapter[0], &pipe, reduce, joint.gasket)?, glue::end_pieces(last, true, adapter[1], &pipe, reduce, joint.gasket)?]
    } else {
        [end_pieces(first, false, kinds[0], &pipe, reduce, joint.gasket), end_pieces(last, true, kinds[1], &pipe, reduce, joint.gasket)]
    };
    let takes = [ends[0].1, ends[1].1];

    // ---- the way it goes ----
    let out = [first.out.filter(|_| first.port || first.diameter.is_some()), last.out.filter(|_| last.port || last.diameter.is_some())];
    let stub = i["stub"].as_f64().unwrap_or(0.0).max(0.0);
    let least = i["least"].as_f64().map(|l| l.max(0.0));
    let least = if glued.is_some() { Some(least.unwrap_or(0.0).max(glue::between(&pipe))) } else { least };
    let on = [first, last].map(|s| (s.on, s.at));
    let boxes = around.boxes.iter().map(|(id, name, lo, hi)| {
        let own = on.map(|(on, at)| on.is_none_or(|o| o == *id) && (0..3).all(|k| at[k] > lo[k] - 2.0 && at[k] < hi[k] + 2.0));
        path::Block { name: name.clone(), lo: *lo, hi: *hi, own }
    });
    let ask = path::Ask { points: points.iter().map(|p| p.at).collect(), out, od: pipe.od(), bend, glued: glued.is_some(), ends: takes, stub, least, boxes: boxes.collect() };
    let kept = &around.kept;
    let before: Option<Vec<V>> = kept["path"].as_array().and_then(|a| a.iter().map(vector).collect()).filter(|p: &Vec<V>| p.len() > 1);
    let auto = i["auto"].as_bool().unwrap_or(true);
    // For drainage: what is level falls along the way. An end in the open
    // goes down with it; one on something stays where it is.
    let slope = i["slope"].as_f64().unwrap_or(0.0).clamp(-20.0, 20.0) / 100.0;
    let held = (last.port || last.diameter.is_some() || last.on.is_some()).then_some(last.at[1]);
    let stiff = |s: path::Stiff| {
        let by = (s.lower.abs() * 10.0).round() / 10.0;
        format!("With a slope of {} % the end would have to be {} mm {}. Move it, or give the route a leg that goes up or down.", round((slope * 1e4).round() / 100.0), round(by), if s.lower > 0.0 { "lower" } else { "higher" })
    };
    let mut way = None;
    let path = if let (true, Some(p)) = (around.as_made, &before) {
        p.clone()
    } else if auto {
        let all = if slope == 0.0 {
            path::ways(&ask)
        } else {
            // Found on the level, to an end as much higher as the shortest
            // way loses: then that way may need no upright leg at all.
            let mut level = path::Ask { points: ask.points.clone(), boxes: ask.boxes.clone(), ..ask };
            let end = level.points.len() - 1;
            if held.is_some() {
                let run: f64 = level.points.windows(2).map(|w| (w[1][0] - w[0][0]).abs() + (w[1][2] - w[0][2]).abs()).sum();
                let y = level.points[end][1] + run * slope;
                level.points[end][1] = if (y - level.points[0][1]).abs() < 1.0 { level.points[0][1] } else { y };
            }
            let mut why = None;
            let mut all: Vec<Vec<V>> = vec![];
            for p in path::ways(&level) {
                match path::drain(&p, slope, held) {
                    Ok(p) if path::short(&p, bend, takes).is_none() => all.push(p),
                    Ok(_) => {}
                    Err(s) => why = why.or(Some(s)),
                }
            }
            if let (true, Some(s)) = (all.is_empty(), why) {
                return Err(stiff(s));
            }
            all.sort_by_cached_key(|p| {
                let c = ask.cost(p);
                (c.0, (c.1 * 1e3).round() as i64)
            });
            all
        };
        if all.is_empty() {
            return Err(format!("There is no room for a route between these points with elbows of radius {radius} mm. Move them apart, or use short elbows or a smaller size."));
        }
        let k = (i["solution"].as_f64().unwrap_or(1.0).max(1.0) as usize - 1) % all.len();
        // Made again for something else, it goes on the way it went, if that
        // is no worse now.
        let was = before.as_ref().filter(|_| kept["solution"] == i["solution"]).map(|p| path::turns(p));
        let again = was.and_then(|t| all.iter().position(|p| path::turns(p) == t)).filter(|n| ask.cost(&all[*n]).0 <= ask.cost(&all[k]).0);
        let k = again.unwrap_or(k);
        way = Some((k + 1, all.len()));
        all[k].clone()
    } else {
        let p = drawn(&ask)?;
        if slope == 0.0 { p } else { path::drain(&p, slope, held).map_err(stiff)? }
    };
    if slope != 0.0 {
        let falls = path.windows(2).filter(|w| w[0][1] != w[1][1] && (w[1][0] - w[0][0]).hypot(w[1][2] - w[0][2]) > 1e-3);
        let fall: f64 = falls.map(|w| w[0][1] - w[1][1]).sum();
        notes.push(format!("Slope {} %, a fall of {} mm in all", round((slope * 1e4).round() / 100.0), round((fall * 10.0).round() / 10.0)));
    }
    if let Some(k) = path::short(&path, bend, takes) {
        let need = cuts(&path, bend);
        let need = need[k] + need[k + 1] + if k == 0 { takes[0] } else { 0.0 } + if k + 2 == path.len() { takes[1] } else { 0.0 };
        return Err(format!("Leg {} is {} mm long, but its elbows and flanges need {} mm. Move the point, or use short elbows.", k + 1, dist(path[k], path[k + 1]).round(), need.ceil()));
    }
    let mut into: Vec<&str> = ask.hits(&path).0.into_iter().map(|b| ask.boxes[b].name.as_str()).collect();
    into.sort();
    into.dedup();
    if !into.is_empty() {
        let more = if into.len() > 3 { format!(" and {} more", into.len() - 3) } else { String::new() };
        notes.push(format!("Warning: it seems to run into {}{more}. {}", into[..into.len().min(3)].join(", "), if auto { "Try another Solution, or a point that leads it round" } else { "Move a point, or turn on Auto Route" }));
    }
    let cut = cuts(&path, bend);
    let legs: Vec<(V, V, f64)> = path.windows(2).filter_map(|w| Some((w[0], unit(sub(w[1], w[0]))?, dist(w[0], w[1])))).collect();

    // ---- the ends and the elbows ----
    let mut pieces: Vec<Placed> = vec![];
    for (e, (list, _)) in ends.iter().enumerate() {
        let (at, u) = if e == 0 { (path[0], legs[0].1) } else { (path[path.len() - 1], legs[legs.len() - 1].1.map(|x| -x)) };
        // Flat against its port, though the pipe falls.
        let square = [first, last][e].out.filter(|_| slope != 0.0 && !list.is_empty());
        let u = match square {
            Some(d) if dot(d, u).clamp(-1.0, 1.0).acos().to_degrees() <= path::PLAY => d,
            Some(_) => {
                notes.push(format!("Warning: the pipe falls too steeply for the flange at the {}. Lead it there with an elbow, or give it less slope", ["start", "end"][e]));
                u
            }
            None => u,
        };
        for (n, (part, turned, from)) in list.iter().enumerate() {
            let tag = format!("{}{}", if e == 0 { "start" } else { "end" }, n + 1);
            let (at, u) = if *turned { (add(at, u, from + part.length), u.map(|x| -x)) } else { (add(at, u, *from), u) };
            let own = size_of([first, last][e], standard).unwrap_or(pipe);
            pieces.push(glue::measured(Placed::new(tag, part.clone(), at, u, side(u, 0.0)), &own));
        }
        // Bolted to the port's own flange.
        let spot = [first, last][e];
        if spot.port && spot.flanged && if glued.is_some() { adapter[e] } else { kinds[e].is_some() } {
            let own = size_of(spot, standard).filter(|_| reduce).unwrap_or(pipe);
            join(&mut pieces, ["start", "end"][e], &own, joint, (at, u, side(u, 0.0)), [spot.thick, glued.map(|_| parts::glued::clamped(&own))], false)?;
        }
    }
    let mut odd: Vec<String> = vec![];
    for n in 1..path.len() - 1 {
        let (u, v) = (legs[n - 1].1, legs[n].1);
        let c = dot(u, v).clamp(-1.0, 1.0);
        let angle = (c.acos().to_degrees() * 1e4).round() / 1e4;
        let angle = glued.and(path::made_for(angle)).unwrap_or(angle);
        if (angle - 90.0).abs() > 0.1 && (angle - 45.0).abs() > 0.1 {
            odd.push(format!("{}°", (angle * 10.0).round() / 10.0));
        }
        let mut e = match glued {
            Some(_) if odd.is_empty() => parts::glued::elbow(&pipe, angle)?,
            Some(_) => return Err(format!("The path turns by {} at point {}. Glued elbows are made in 45° and 90° only: move a point, or turn on Auto Route.", odd[0], n + 1)),
            None => parts::elbow(&pipe, radius, angle),
        };
        e.ports.clear();
        let toward = unit(add(v, u, -c)).ok_or("Two legs of the path are in one line.")?;
        pieces.push(Placed::new(format!("elbow{n}"), e, add(path[n], u, -cut[n]), u, toward));
    }

    if !odd.is_empty() {
        notes.push(format!("Warning: an elbow of {}. Elbows are made in 45° and 90°, others have to be cut", odd.join(", ")));
    }

    // ---- valves and tees, on the nearest leg ----
    let dropped = |k: &str| -> Vec<Value> { spots(&i[k]).into_iter().map(|s| s.item).collect() };
    let (valve_items, tee_items) = (dropped("valves"), dropped("tees"));
    for (n, v) in valve_items.iter().enumerate() {
        goes_in(v, &format!("Valve {}", n + 1), &pipe, &mut notes)?;
    }
    let joint_items = dropped("flanged");
    for (n, v) in joint_items.iter().enumerate() {
        goes_in(v, &format!("Flanged joint {}", n + 1), &pipe, &mut notes)?;
    }
    for (n, v) in tee_items.iter().enumerate() {
        goes_in(v, &format!("Tee {}", n + 1), &pipe, &mut notes)?;
    }
    let (valves, valve_marks) = placed_on(&path, spots(&i["valves"]), &kept["valves"]);
    let (tees, tee_marks) = placed_on(&path, spots(&i["tees"]), &kept["tees"]);
    let (between, joint_marks) = placed_on(&path, spots(&i["flanged"]), &kept["flanged"]);
    let (saddles, saddle_marks) = placed_on(&path, spots(&i["saddles"]), &kept["saddles"]);
    // Into the sockets a clamp cannot go.
    let deep = glued.map_or(0.0, |g| g.elbow90.depth());
    let mut inline: Vec<Vec<Inline>> = legs.iter().map(|_| vec![]).collect();
    let mut put = |at: V, shift: f64, [half, reach]: [f64; 2], bare: bool, what: String, make: Box<dyn Fn(V, V) -> Result<Vec<Placed>, String>>| {
        let on = |l: &(V, V, f64)| {
            let t = dot(sub(at, l.0), l.1).clamp(0.0, l.2);
            (t, dist(add(l.0, l.1, t), at))
        };
        let near = legs.iter().map(on).enumerate().min_by(|a, b| a.1.1.total_cmp(&b.1.1));
        if let Some((k, (t, _))) = near {
            inline[k].push(Inline { at: t + shift, half, reach: reach.max(half + deep), bare, what, make });
        }
    };
    let kind_of = |t: &str| match t {
        t if t.starts_with("Ball") => Valve::Ball,
        t if t.starts_with("Check") => Valve::Check,
        _ => Valve::Gate,
    };
    let angle = i["valve_turn"].as_f64().unwrap_or(0.0);
    for (n, at) in valves.into_iter().enumerate() {
        if glued.is_some() {
            let ([a, b], mut v) = (parts::glued::valve_reach(&pipe)?, parts::glued::valve(&pipe)?);
            v.ports.clear();
            let half = (a + b) / 2.0;
            let make = move |at: V, u: V| Ok(vec![Placed::new(format!("valve{}", n + 1), v.clone(), add(at, u, -half), u, side(u, angle))]);
            put(at, (b - a) / 2.0, [half; 2], false, format!("Valve {}", n + 1), Box::new(make));
            continue;
        }
        // One from the library is what it was there.
        let own = text(&valve_items[n], "type");
        let kind = kind_of(if own.is_empty() { text(i, "valve_type") } else { own });
        let (mut v, mut f) = (parts::valve(&pipe, kind), parts::flange(&pipe, Kind::WeldNeck));
        v.ports.clear();
        f.ports.clear();
        let (half, neck) = (v.length / 2.0, f.length);
        let make = move |at: V, u: V| {
            // Turned with the valve, so that their holes meet.
            let (back, up, apart) = (u.map(|x| -x), side(u, angle), half + joint.gasket);
            let mut all = vec![
                Placed::new(format!("valve{}", n + 1), v.clone(), add(at, u, -half), u, up),
                Placed::new(format!("valve{}in", n + 1), f.clone(), add(at, u, -apart), back, up),
                Placed::new(format!("valve{}out", n + 1), f.clone(), add(at, u, apart), u, up),
            ];
            // The heads are on the valve, where there is less room.
            for (end, u) in [("in", back), ("out", u)] {
                join(&mut all, &format!("valve{}{end}", n + 1), &pipe, joint, (add(at, u, half), u, up), [None; 2], false)?;
            }
            Ok(all)
        };
        put(at, 0.0, [half + neck + joint.gasket; 2], false, format!("Valve {}", n + 1), Box::new(make));
    }
    let turns = angles(i, "branch_turns", "branch_turn", tees.len())?;
    for (n, at) in tees.into_iter().enumerate() {
        let mut t = if glued.is_some() { parts::glued::tee(&pipe)? } else { parts::tee(&pipe) };
        t.ports.retain(|p| p.name == "branch");
        let (half, angle) = (pipe.size.tee, turns[n]);
        let make = move |at: V, u: V| Ok(vec![Placed::new(format!("tee{}", n + 1), t.clone(), add(at, u, -half), u, side(u, angle))]);
        put(at, 0.0, [half; 2], false, format!("Tee {}", n + 1), Box::new(make));
    }
    // A pair of flanges, where the pipe has to come apart again.
    for (n, at) in between.into_iter().enumerate() {
        let own = text(&joint_items[n], "type");
        let slip = if own.is_empty() { text(i, "flanged_type") } else { own }.starts_with("Slip");
        let (mut f, thick) = match glued {
            Some(_) => (parts::glued::adapter(&pipe)?, parts::glued::clamped(&pipe)),
            None => (parts::flange(&pipe, if slip { Kind::SlipOn } else { Kind::WeldNeck }), pipe.flange().t),
        };
        f.ports.clear();
        let (half, angle) = (f.length + joint.gasket / 2.0, i["flanged_turn"].as_f64().unwrap_or(0.0));
        let reach = half.max(joint.gasket / 2.0 + parts::stands_out(&pipe, thick, &joint));
        let make = move |at: V, u: V| {
            let (back, up, tag) = (u.map(|x| -x), side(u, angle), format!("joint{}", n + 1));
            let mut all = vec![
                Placed::new(format!("{tag}in"), f.clone(), add(at, u, -joint.gasket / 2.0), back, up),
                Placed::new(format!("{tag}out"), f.clone(), add(at, u, joint.gasket / 2.0), u, up),
            ];
            join(&mut all, &tag, &pipe, joint, (add(at, u, -joint.gasket / 2.0), u, up), [Some(thick); 2], false)?;
            Ok(all)
        };
        put(at, 0.0, [half, reach], glued.is_none() && slip, format!("Flanged joint {}", n + 1), Box::new(make));
    }

    // ---- the saddle clamps, for which joints make room ----
    let place = |at: V| {
        let on = legs.iter().map(|l| dot(sub(at, l.0), l.1).clamp(0.0, l.2)).enumerate();
        on.min_by(|a, b| dist(add(legs[a.0].0, legs[a.0].1, a.1), at).total_cmp(&dist(add(legs[b.0].0, legs[b.0].1, b.1), at)))
    };
    let clamp = match saddles.is_empty() {
        true => None,
        false => {
            let asked = text(i, if glued.is_some() { "glued_saddle" } else { "saddle_size" });
            // As large as half the pipe, if none is chosen.
            let branch = if asked.is_empty() || asked.starts_with("Auto") {
                all.iter().filter_map(|s| Pipe::of(s.dn, standard)).filter(|b| b.od() <= pipe.od() * 0.57).last().ok_or(format!("There is no branch that small for a saddle clamp on {}.", pipe.label()))?
            } else {
                // Not made another in silence.
                sized(asked, standard).ok_or(format!("There is no {asked} in {} for the branch of a saddle clamp. Choose another size, or add it to the range.", text(i, "standard")))?
            };
            if !parts::saddle::fits(&pipe, &branch) {
                return Err(format!("A saddle clamp on {} cannot have a branch of {}. Choose a smaller one, or a tee.", pipe.label(), branch.label()));
            }
            Some(parts::saddle::saddle(&pipe, &branch))
        }
    };
    let clamped: Vec<(usize, f64)> = if clamp.is_some() { saddles.iter().filter_map(|at| place(*at)).collect() } else { vec![] };

    // ---- the pipes between them ----
    let (mut bits, mut seams) = (0, 0);
    // Where a saddle cannot go: into the sockets, and on what is in the line.
    let mut taken: Vec<Vec<(f64, f64)>> = vec![];
    let mut small: Vec<String> = vec![];
    let end = legs.len() - 1;
    for (k, (from, u, l)) in legs.iter().enumerate() {
        let lo = if k == 0 { takes[0] } else { cut[k] };
        let hi = l - if k == end { takes[1] } else { cut[k + 1] };
        let mut list = std::mem::take(&mut inline[k]);
        list.sort_by(|a, b| a.at.total_cmp(&b.at));
        let need: f64 = list.iter().map(|x| 2.0 * x.half).sum();
        if need > hi - lo + 1e-6 {
            return Err(format!("{} does not fit in leg {}: {} mm are needed between its elbows, and there are {} mm.", list[0].what, k + 1, need.ceil(), (hi - lo).floor()));
        }
        // Moved along the leg as far as they need to fit side by side.
        let mut from_here = lo;
        for x in &mut list {
            x.at = x.at.max(from_here + x.half);
            from_here = x.at + x.half;
        }
        let mut upto = hi;
        for x in list.iter_mut().rev() {
            x.at = x.at.min(upto - x.half);
            upto = x.at - x.half;
        }
        apart(&mut list, lo, hi, least.unwrap_or(0.0), glued.is_none());
        // An end that nothing is welded to has no gap; a slip-on flange neither.
        let bare = |e: usize| ends[e].0.is_empty() || (ends[e].0.len() == 1 && kinds[e] == Some(Kind::SlipOn));
        let mut at = lo;
        let mut before = if k == 0 && bare(0) { 0.0 } else { gap };
        let mut joints: Vec<(f64, f64)> = vec![];
        let stops: Vec<(f64, f64, f64)> = list.iter().map(|x| (x.at - x.half, x.at + x.half, if x.bare { 0.0 } else { gap })).chain([(hi, hi, if k == end && bare(1) { 0.0 } else { gap })]).collect();
        for (n, (stop, next, after)) in stops.iter().enumerate() {
            let (mut a, b) = (at + before, stop - after);
            let mut cuts: Vec<(f64, f64)> = vec![];
            while b - a > 0.05 {
                // The first goes into a fitting, or is an end: its socket is
                // sawn off.
                let whole = if cuts.is_empty() { stock - flared } else { stock };
                let mut one = if stock > 0.0 { (b - a).min(whole) } else { b - a };
                // Not a bit left over that is too short to weld in; the last
                // with a socket goes into the next fitting with its other end.
                let (left, least) = (b - a - one, least.unwrap_or(0.0));
                let (rest, need) = if belled { (left + bell, least.max(flared + deep + pipe.wall() * 2.0)) } else { (left - seam, least) };
                if left > 0.05 && rest < need && one > 2.0 * need {
                    one -= need - rest;
                }
                // Its joint not under a clamp: the pipe ends before that one.
                if let (Some(c), true) = (&clamp, b - a - one > 0.05) {
                    let (back, on) = if belled { (bell, flared - bell) } else { (deep, seam + deep) };
                    let joint = |one: f64| (a + one - back, a + one + on);
                    let half = c.length / 2.0;
                    let mut sites: Vec<f64> = clamped.iter().filter(|c| c.0 == k).map(|c| c.1).collect();
                    sites.sort_by(f64::total_cmp);
                    let mut less = one;
                    for x in sites.into_iter().rev() {
                        if joint(less).0 < x + half - 1e-6 && joint(less).1 > x - half + 1e-6 {
                            less = x - half - on - a;
                        }
                    }
                    if less > least.max(glue::between(&pipe)).max(1.0) {
                        one = less;
                    }
                    joints.push(joint(one));
                }
                cuts.push((a, one));
                // The last: the next would only go into its own end.
                if b - a - one <= 0.05 {
                    break;
                }
                // Each has to lead on, or there would be no end of them.
                if (belled && one < bell + 1.0) || cuts.len() > 20_000 {
                    return Err("The stock length is too short for this way. Give more, or 0 for pipes in one piece.".into());
                }
                a += one + if belled { -bell } else { seam };
            }
            let count = cuts.len();
            if count == 0 && glued.is_some() && !list.is_empty() | (legs.len() > 1) {
                small.push("0 mm".into());
            }
            if glued.is_some() && !belled {
                for (a, one) in cuts.iter().skip(1).map(|c| (c.0 - seam, seam)) {
                    let mut c = parts::glued::coupling(&pipe)?;
                    c.ports.clear();
                    seams += 1;
                    debug_assert!((c.length - one).abs() < 1e-9);
                    pieces.push(Placed::new(format!("coupling{seams}"), c, add(*from, *u, a), *u, side(*u, 0.0)));
                }
            }
            for (m, (a, one)) in cuts.into_iter().enumerate() {
                // Never rounded up: it would run into what it ends at.
                let one = (one * 1e3 + 1e-3).floor() / 1e3;
                let sleeve = belled && m > 0;
                let mut p = if sleeve { parts::glued::socketed(&pipe, one)? } else { parts::pipe(&pipe, one) };
                // A free end is where the next route can start.
                let port = |p: &Part, name, l, dir| parts::Port { name, at: p.along(l), out: p.along(dir), size: pipe.label(), kind: "pipe", thick: 0.0 };
                if k == 0 && n == 0 && m == 0 && ends[0].0.is_empty() && !first.port {
                    p.ports.push(port(&p, "start", 0.0, -1.0));
                }
                if k == end && n + 1 == stops.len() && m + 1 == count && ends[1].0.is_empty() && !last.port {
                    p.ports.push(port(&p, "end", one, 1.0));
                }
                bits += 1;
                if least.is_some_and(|l| one < l - 2.0 * gap - 0.05) {
                    small.push(format!("{} mm", (one * 10.0).round() / 10.0));
                }
                let mut placed = Placed::new(format!("pipe{bits}"), p, add(*from, *u, a), *u, side(*u, 0.0));
                placed.cut = Some((one, if sleeve { parts::glued::weight(&pipe, one) } else { parts::mass(&pipe, one) }));
                placed.size = pipe.short();
                pieces.push(placed);
            }
            (at, before) = (*next, if list.get(n).is_some_and(|x| x.bare) { 0.0 } else { gap });
        }
        taken.push(list.iter().map(|x| (x.at - x.reach, x.at + x.reach)).chain([(f64::NEG_INFINITY, lo + deep), (hi - deep, f64::INFINITY)]).chain(joints).collect());
        for x in &list {
            pieces.extend((x.make)(add(*from, *u, x.at), *u)?);
        }
    }

    // ---- saddles, on the pipes, which are not cut for them ----
    if let Some(part) = clamp {
        let turns = angles(i, "saddle_turns", "saddle_turn", saddles.len())?;
        for (n, at) in saddles.iter().enumerate() {
            let Some((k, t)) = place(*at) else { continue };
            // The nearest place with room, beside the others.
            let w = part.length / 2.0;
            let free = |x: f64| taken[k].iter().all(|(a, b)| x + w <= a + 1e-6 || x - w >= b - 1e-6);
            let place = std::iter::once(t).chain(taken[k].iter().flat_map(|(a, b)| [a - w, b + w])).filter(|x| x.is_finite() && free(*x)).min_by(|a, b| (a - t).abs().total_cmp(&(b - t).abs()));
            let Some(x) = place else {
                return Err(format!("Saddle clamp {} does not fit in leg {}: it needs {} mm of free pipe.", n + 1, k + 1, part.length));
            };
            taken[k].push((x - w, x + w));
            pieces.push(Placed::new(format!("saddle{}", n + 1), part.clone(), add(legs[k].0, legs[k].1, x - w), legs[k].1, side(legs[k].1, turns[n])));
        }
    }
    // Its own color, on the pipes and what joins them. It belongs to the
    // component, not to its part: a coupling is one article in every color.
    if let Some(c) = rgb(&i["color"]).filter(|_| i["paint"] == true) {
        for p in &mut pieces {
            if ["pipe", "elbow", "tee", "coupling", "start", "end", "joint"].iter().any(|t| p.tag.starts_with(t)) && !parts::in_joint(&p.tag) {
                p.color = Some(c);
            }
        }
    }
    if !small.is_empty() {
        notes.push(format!("Warning: a pipe of only {}, {}. Move a point, a valve or a tee", small.join(", "), if glued.is_some() { format!("and the sockets on it need {} mm", least.unwrap_or(0.0)) } else { "shorter than the Shortest pipe".into() }));
    }
    for (s, which) in [(first, "start"), (last, "end")] {
        if let Some(p) = size_of(s, standard).filter(|p| s.port && p.size.dn != pipe.size.dn) {
            notes.push(format!("The port at the {which} is {}{}", p.label(), if reduce { ": a reducer was added" } else { "" }));
        }
    }
    let data = json!({"path": path, "solution": i["solution"], "valves": valve_marks, "tees": tee_marks, "flanged": joint_marks, "saddles": saddle_marks});
    Ok(Route { pipe, pieces, way, notes, data })
}

/// Moves what is in the line of a leg a little, where the pipe beside it
/// would be shorter than `least`: as far off as that, or against the next.
/// Glued ones never touch: there is always a pipe between two sockets.
fn apart(list: &mut [Inline], lo: f64, hi: f64, least: f64, touch: bool) {
    let small = |x: f64| (!touch || x > 0.05) && x < least - 0.05;
    let mut from = lo;
    for n in 0..list.len() {
        let end = list.get(n + 1).map_or(hi, |x| x.at - x.half);
        let x = &mut list[n];
        let (before, after) = (x.at - x.half - from, end - x.at - x.half);
        if small(before) {
            let more = least - before;
            let on = !small(after - more) && after >= more;
            x.at += if on && (!touch || before > least / 2.0) { more } else if touch { -before } else { 0.0 };
        } else if small(after) && end == hi {
            let more = least - after;
            let back = !small(before - more) && before >= more;
            x.at += if back && (!touch || after > least / 2.0) { -more } else if touch { after } else { 0.0 };
        }
        from = x.at + x.half;
    }
}

/// The path as it was drawn, with a straight piece out of a port that the
/// next point is not in front of.
fn drawn(a: &path::Ask) -> Result<Vec<V>, String> {
    let mut p = a.points.clone();
    let stub = |at: V, to: V, out: Option<V>, take: f64| {
        let out = out?;
        let straight = unit(sub(to, at)).is_some_and(|u| dot(u, out) > 1.0 - 1e-6);
        (!straight).then(|| add(at, out, a.stub.max(take + a.bend.square + 0.25 * a.od)))
    };
    let n = p.len();
    let (s, e) = (stub(p[0], p[1], a.out[0], a.ends[0]), stub(p[n - 1], p[n - 2], a.out[1], a.ends[1]));
    p.splice(n - 1..n - 1, e);
    p.splice(1..1, s);
    path::corners(&p).ok_or("The path turns back on itself. Add a point to lead it round, or turn on Auto Route.".into())
}

/// A fitting on a port, the end of a pipe or a point, with the flange it
/// needs to be bolted or welded there.
pub fn fitting(i: &Value) -> Result<(Vec<Placed>, String), String> {
    let standard = standard(i);
    sizes::all(standard)?;
    let at = spots(&i["at"]).into_iter().next().ok_or("Pick where it goes: a port, the end of a pipe or a point.")?;
    if let Some(n) = strange(&at, standard) {
        return Err(format!("The port here has the size \"{n}\", which is not one Routing has ({}). Give the port one of these sizes.", known(standard, n)));
    }
    let pipe = size_of(&at, standard).or_else(|| chosen(i, standard)).ok_or("This size is not known.")?;
    if pipe.glue().is_some() {
        return glue::fitting(i, &at, &pipe);
    }
    let turn = i["turn"].as_f64().unwrap_or(0.0);
    let u = at.out.unwrap_or([0.0, 1.0, 0.0]);
    let back = u.map(|x| -x);
    let kind = text(i, "type");
    let mut out: Vec<Placed> = vec![];
    let mut p = at.at;
    // One side of a joint has the flange already, when it is a flange port.
    // The other goes on where this leads, behind the gasket.
    let j = joint(i);
    let meet = |out: &mut Vec<Placed>, tag: &str, p: &mut V, deg: f64, heads: bool| {
        join(out, tag, &pipe, j, (*p, u, side(u, deg)), [at.thick.filter(|_| at.flanged && tag.is_empty()), None], heads)?;
        *p = add(*p, u, j.gasket);
        Ok::<(), String>(())
    };
    let neck = |tag: &str, p: V, along: V, keep: &str, deg: f64| {
        let mut f = parts::flange(&pipe, Kind::WeldNeck);
        f.ports.retain(|q| q.name == keep);
        Placed::new(tag, f, p, along, side(u, deg))
    };
    let flange_first = |out: &mut Vec<Placed>, p: &mut V| {
        if at.flanged {
            meet(out, "", p, 0.0, false)?;
            out.push(neck("flange", *p, u, "", 0.0));
            *p = add(*p, u, pipe.flange().neck);
        }
        Ok::<(), String>(())
    };
    let main = |part: Part, p: V, u: V| Placed::new("body", part, p, u, side(u, turn));
    match kind {
        k if k.ends_with("flange") => {
            let kind = if k.starts_with("Weld") { Kind::WeldNeck } else if k.starts_with("Slip") { Kind::SlipOn } else { Kind::Blind };
            let mut f = parts::flange(&pipe, kind);
            let l = f.length;
            if at.flanged || kind == Kind::Blind {
                f.ports.retain(|q| q.name == "pipe");
                if !at.flanged && at.port {
                    // Something to bolt it to.
                    out.push(neck("flange", add(p, u, pipe.flange().neck), back, "", turn));
                    p = add(p, u, pipe.flange().neck);
                }
                if at.port {
                    meet(&mut out, "", &mut p, turn, false)?;
                }
                out.push(main(f, p, u));
            } else {
                f.ports.retain(|q| q.name == "face");
                out.push(main(f, add(p, u, l), back));
            }
        }
        k if k.ends_with("valve") => {
            let kind = if k.starts_with("Ball") { Valve::Ball } else if k.starts_with("Check") { Valve::Check } else { Valve::Gate };
            if !at.flanged && at.port {
                p = add(p, u, pipe.flange().neck);
                out.push(neck("flange", p, back, "", turn));
            }
            let mut v = parts::valve(&pipe, kind);
            let l = v.length;
            let companion = i["companion"].as_bool().unwrap_or(true);
            v.ports.retain(|q| if q.name == "in" { !at.port } else { !companion });
            if at.port {
                meet(&mut out, "", &mut p, turn, true)?;
            }
            out.push(main(v, p, u));
            if companion {
                p = add(p, u, l);
                meet(&mut out, "companion", &mut p, turn, false)?;
                out.push(neck("companion", p, u, "pipe", turn));
            }
        }
        "Tee" => {
            flange_first(&mut out, &mut p)?;
            let mut t = parts::tee(&pipe);
            t.ports.retain(|q| q.name != "in" || !at.port);
            out.push(main(t, p, u));
        }
        "Reducer" => {
            flange_first(&mut out, &mut p)?;
            let list = || SIZES.iter().map(|s| Pipe { size: s, standard });
            let place = list().position(|q| q.size.dn == pipe.size.dn).unwrap_or(0);
            let other = sized(text(i, "second"), standard).filter(|q| q.size.dn != pipe.size.dn).or_else(|| list().nth(if place > 0 { place - 1 } else { 1 })).ok_or("Choose the second size.")?;
            if other.od() < pipe.od() {
                let mut r = parts::reducer(&pipe, &other);
                r.ports.retain(|q| q.name != "large" || !at.port);
                out.push(main(r, p, u));
            } else {
                let mut r = parts::reducer(&other, &pipe);
                r.ports.retain(|q| q.name != "small" || !at.port);
                let l = r.length;
                out.push(main(r, add(p, u, l), back));
            }
        }
        k if k.starts_with("Elbow") => {
            flange_first(&mut out, &mut p)?;
            let mut e = parts::elbow(&pipe, pipe.size.long, if k.contains("45") { 45.0 } else { 90.0 });
            e.ports.retain(|q| q.name != "in" || !at.port);
            out.push(main(e, p, u));
        }
        "Cap" => {
            flange_first(&mut out, &mut p)?;
            let mut c = parts::cap(&pipe);
            c.ports.retain(|_| !at.port);
            out.push(main(c, p, u));
        }
        k => return Err(format!("There is no fitting {k}.")),
    }
    let told = out.iter().find(|p| p.tag == "body").map(|p| p.part.name.clone()).unwrap_or_default();
    Ok((out, told))
}

/// A pump or a tank with ports, free to be moved and mated.
fn equipment(request: &Value) -> Result<Value, String> {
    let i = &request["inputs"];
    let pipe = sized(text(i, "size"), standard(i)).ok_or("This size is not known.")?;
    let at = spots(&i["at"]).into_iter().next().map_or([0.0; 3], |s| s.at);
    let tank = text(i, "type").contains("tank") || text(i, "type").contains("Tank");
    let part = if tank { parts::tank(&pipe) } else { parts::pump(&pipe) };
    let used: Vec<&str> = request["model"]["components"].as_array().into_iter().flatten().filter_map(|c| c["tag"].as_str()).collect();
    let tag = (1..).map(|n| format!("equipment{n}")).find(|t| !used.contains(&t.as_str())).unwrap_or_default();
    let (u, up) = (path::turned([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], i["turn"].as_f64().unwrap_or(0.0)), [0.0, 1.0, 0.0]);
    let placed = Placed::new(tag, part, [0.0; 3], u, path::cross(u, up));
    let name = words::name(&placed.part.name, text(request, "language"));
    let mut step = placed.step(text(request, "language"), group(request));
    // It stands on the point.
    step["args"]["position"] = json!(add(at, up, placed.part.length));
    step["args"]["fixed"] = json!(false);
    Ok(json!({"ok": true, "message": format!("{name}. Drag it, or mate it; then draw a route from its ports."), "edit": {"steps": [step]}}))
}

fn check(request: &Value, ask: &mut dyn FnMut(Value) -> Value) -> Result<Value, String> {
    let own: Vec<(&str, &str)> = request["model"]["components"].as_array().into_iter().flatten().filter_map(|c| Some((c["name"].as_str()?, c["tag"].as_str()?))).filter(|c| !c.1.starts_with("equipment")).collect();
    if own.is_empty() {
        return Ok(json!({"ok": true, "message": "There are no routes in this assembly."}));
    }
    let said = ask(json!({"id": 1, "ask": "check_interference"}));
    if let Some(e) = said["error"].as_str() {
        return Err(e.into());
    }
    let mine = |v: &Value| v.as_str().is_some_and(|n| own.iter().any(|o| n.starts_with(o.0)));
    let hits: Vec<String> = said["result"]["overlaps"].as_array().into_iter().flatten().filter(|o| mine(&o["a"]) || mine(&o["b"])).map(|o| format!("{} and {}: {} mm³", o["a"].as_str().unwrap_or("?"), o["b"].as_str().unwrap_or("?"), o["volume_mm3"])).collect();
    let told = match hits.len() {
        0 => "No pipe or fitting runs into anything.".to_string(),
        n => format!("{n} place{} where a pipe or fitting runs into something:\n{}", if n == 1 { "" } else { "s" }, hits.iter().take(20).cloned().collect::<Vec<_>>().join("\n")),
    };
    Ok(json!({"ok": true, "message": told}))
}

/// Its name, and the shop's code.
type Article = (String, &'static str);

/// What the features of the document are made of now.
struct Made {
    name: String,
    /// Article, cut length, mass.
    pipes: Vec<(Article, f64, f64)>,
    others: Vec<Article>,
    error: Option<String>,
}

fn made(request: &Value) -> Vec<Made> {
    let mut out = vec![];
    for f in request["features"].as_array().into_iter().flatten().filter(|f| f["suppressed"] != true) {
        let name = f["name"].as_str().unwrap_or_default().to_string();
        // Bolts are bought with their nuts and washers one by one, also where
        // a set of them is one component.
        let mut inputs = f["inputs"].clone();
        inputs["bolt_rows"] = "Bolts, nuts and washers".into();
        let (pieces, error) = match f["command"].as_str() {
            Some("route") => route_in(&free::take(request, &inputs, f["id"].as_u64(), &f["data"], "points", &Around::default()).inputs, &Around { kept: f["data"].clone(), as_made: true, ..Default::default() }).map_or_else(|e| (vec![], Some(e)), |r| (r.pieces, None)),
            Some("fitting") => fitting(&free::take(request, &inputs, f["id"].as_u64(), &f["data"], "at", &Around::default()).inputs).map_or_else(|e| (vec![], Some(e)), |r| (r.0, None)),
            _ => continue,
        };
        let one = |p: &Placed| (words::name(article(&p.part.name), text(request, "language")), p.part.code.unwrap_or_default());
        let pipes = pieces.iter().filter_map(|p| Some((one(p), p.cut?.0, p.cut?.1))).collect();
        let others = pieces.iter().filter(|p| p.cut.is_none()).flat_map(|p| {
            let (name, n) = parts::pieces(&p.part.name).unwrap_or((p.part.name.clone(), 1));
            std::iter::repeat_n((words::name(&name, text(request, "language")), p.part.code.unwrap_or_default()), n)
        }).collect();
        out.push(Made { name, pipes, others, error });
    }
    out
}

fn counted(names: impl Iterator<Item = Article>) -> Vec<(Article, usize)> {
    let mut all = std::collections::BTreeMap::new();
    names.for_each(|n| *all.entry(n).or_insert(0) += 1);
    all.into_iter().collect()
}

fn tidy(x: f64, places: i32) -> f64 {
    let k = 10f64.powi(places);
    (x * k).round() / k
}

fn cut_list(request: &Value) -> Result<Value, String> {
    let all = made(request);
    if all.is_empty() {
        return Ok(json!({"ok": true, "message": "There are no routes in this assembly."}));
    }
    let cell = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    // As the spreadsheets of that language read it.
    let language = text(request, "language");
    let say = |w| words::listed(w, language);
    let (sep, number) = (if words::comma(language) { ";" } else { "," }, |x: f64| words::numbers(&x.to_string(), language));
    let row = |cells: &[String]| format!("{}\r\n", cells.join(sep));
    let mut t = row(&["Route", "Item", "Quantity", "Cut length (mm)", "Mass (kg)", "Reference"].map(|w| say(w).to_string()));
    let (mut length, mut mass) = (0.0, 0.0);
    for m in &all {
        // Pipes cut alike are one row.
        let mut rows: Vec<(Article, f64, f64, usize)> = vec![];
        for (n, l, kg) in &m.pipes {
            length += l;
            mass += kg;
            match rows.iter_mut().find(|r| r.0 == *n && (r.1 - l).abs() < 0.05) {
                Some(r) => r.3 += 1,
                None => rows.push((n.clone(), *l, *kg, 1)),
            }
        }
        rows.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
        for (n, l, kg, q) in rows {
            t += &row(&[cell(&m.name), cell(&words::numbers(&n.0, language)), q.to_string(), number(tidy(l, 1)), number(tidy(kg * q as f64, 2)), cell(n.1)]);
        }
        for (n, q) in counted(m.others.iter().cloned()) {
            t += &row(&[cell(&m.name), cell(&words::numbers(&n.0, language)), q.to_string(), String::new(), String::new(), cell(n.1)]);
        }
    }
    t += &row(&[say("Total pipe").to_string(), String::new(), String::new(), number(tidy(length, 1)), number(tidy(mass, 2)), String::new()]);
    let name = "Cut List.csv";
    // (With its mark, so that spreadsheets read the ° right.)
    std::fs::write(std::path::Path::new(text(request, "work_dir")).join(name), format!("\u{feff}{t}")).map_err(|e| format!("The cut list could not be written: {e}"))?;
    Ok(json!({"ok": true, "message": format!("{} mm of pipe, {} kg.", tidy(length, 1), tidy(mass, 2)), "files": [name]}))
}

fn panel(request: &Value) -> Value {
    let told = |a: &Article| if a.1.is_empty() { a.0.clone() } else { format!("{} · {}", a.0, a.1) };
    let mut items = vec![];
    for (n, m) in made(request).into_iter().enumerate() {
        items.push(json!({"kind": "heading", "text": m.name}));
        if let Some(e) = m.error {
            items.push(json!({"kind": "label", "text": e}));
            continue;
        }
        if !m.pipes.is_empty() {
            let mut rows: Vec<Value> = m.pipes.iter().map(|(p, l, _)| json!([told(p), tidy(*l, 1)])).collect();
            rows.push(json!(["Total", tidy(m.pipes.iter().map(|p| p.1).sum(), 1)]));
            items.push(json!({"kind": "table", "id": format!("pipes{n}"), "columns": ["Pipe", "Cut length, mm"], "rows": rows}));
        }
        if !m.others.is_empty() {
            let rows: Vec<Value> = counted(m.others.into_iter()).into_iter().map(|(n, q)| json!([told(&n), q])).collect();
            items.push(json!({"kind": "table", "id": format!("others{n}"), "columns": ["Fitting", "Quantity"], "rows": rows}));
        }
    }
    if items.is_empty() {
        items.push(json!({"kind": "label", "text": "No routes yet. Put equipment with ports in the assembly, then Piping, Route."}));
    }
    json!({"ok": true, "panel": {"title": "Route List", "items": items}})
}

#[cfg(test)]
mod tests;
