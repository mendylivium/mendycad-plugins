//! Sizes of pipes and fittings, mm. Steel is in here; PVC-U is read from
//! `ranges/pvc-u.json` beside the program, where its values can be changed.

use serde_json::Value;
use std::path::PathBuf;
use std::sync::OnceLock;

pub struct Size {
    pub dn: &'static str,
    pub nps: &'static str,
    /// Outside diameter and wall, EN 10220 (the usual walls).
    pub iso: (f64, f64),
    /// Outside diameter, wall of schedule 40 and of schedule 80, ASME B36.10.
    pub asme: (f64, f64, f64),
    /// Radius of a 90° elbow: long (1.5 D) and short (1 D); EN 10253, ASME B16.9.
    pub long: f64,
    pub short: f64,
    /// Middle to end of an equal tee.
    pub tee: f64,
    /// Length of a cap, and of a reducer whose large end this is.
    pub cap: f64,
    pub reducer: f64,
    pub pn16: Flange,
    pub class150: Flange,
    /// Between the faces of a flanged valve: EN 558 series 14, ASME B16.10.
    pub valve: (f64, f64),
    /// Its pipes are glued into sockets, not welded.
    pub glue: Option<Glue>,
}

/// A glued fitting from its center: to where the pipe stops, to the mouth of
/// the socket, and the outside of the socket.
#[derive(Clone, Copy, Debug)]
pub struct Socket {
    pub stop: f64,
    pub mouth: f64,
    pub out: f64,
}

impl Socket {
    pub fn depth(&self) -> f64 {
        self.mouth - self.stop
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Glue {
    pub elbow90: Socket,
    pub elbow45: Socket,
    pub tee: Socket,
    /// Between two pipes in a coupling.
    pub rib: f64,
    /// How deep the socket at the end of a pipe is.
    pub socket: f64,
    /// The flange its adapter is bolted to; none is made for some sizes.
    pub flange: Option<&'static str>,
    /// To the stop at the inlet and at the outlet, outside, height.
    pub valve: Option<[f64; 4]>,
    /// kg per mm³.
    pub density: f64,
    /// The codes of the shop, by fitting.
    pub codes: &'static Value,
}

/// Outside, bolt circle, holes and their size, thickness, length through the hub.
#[derive(Clone, Copy)]
pub struct Flange {
    pub od: f64,
    pub circle: f64,
    pub holes: u32,
    pub hole: f64,
    pub t: f64,
    pub neck: f64,
}

const fn f(od: f64, circle: f64, holes: u32, hole: f64, t: f64, neck: f64) -> Flange {
    Flange { od, circle, holes, hole, t, neck }
}

macro_rules! sizes {
    ($($dn:literal $nps:literal $iso:expr, $asme:expr, $elbow:expr, $tee:expr, $cap:expr, $red:expr, $pn:expr, $cl:expr, $valve:expr;)*) => {
        pub const SIZES: &[Size] = &[$(Size { dn: $dn, nps: $nps, iso: $iso, asme: $asme, long: $elbow.0, short: $elbow.1, tee: $tee, cap: $cap, reducer: $red, pn16: $pn, class150: $cl, valve: $valve, glue: None }),*];
    };
}

sizes! {
    "DN15" "NPS 1/2" (21.3, 2.6), (21.3, 2.77, 3.73), (38.0, 38.0), 25.4, 25.4, 38.1, f(95.0, 65.0, 4, 14.0, 16.0, 38.0), f(88.9, 60.3, 4, 15.9, 11.1, 47.6), (115.0, 108.0);
    "DN20" "NPS 3/4" (26.9, 2.6), (26.7, 2.87, 3.91), (38.0, 38.0), 28.6, 25.4, 38.1, f(105.0, 75.0, 4, 14.0, 18.0, 40.0), f(98.4, 69.9, 4, 15.9, 12.7, 52.4), (120.0, 117.0);
    "DN25" "NPS 1" (33.7, 3.2), (33.4, 3.38, 4.55), (38.0, 25.0), 38.1, 38.1, 50.8, f(115.0, 85.0, 4, 14.0, 18.0, 40.0), f(108.0, 79.4, 4, 15.9, 14.3, 55.6), (125.0, 127.0);
    "DN32" "NPS 1 1/4" (42.4, 3.2), (42.2, 3.56, 4.85), (48.0, 32.0), 47.6, 38.1, 50.8, f(140.0, 100.0, 4, 18.0, 18.0, 42.0), f(117.5, 88.9, 4, 15.9, 15.9, 57.2), (130.0, 140.0);
    "DN40" "NPS 1 1/2" (48.3, 3.2), (48.3, 3.68, 5.08), (57.0, 38.0), 57.2, 38.1, 63.5, f(150.0, 110.0, 4, 18.0, 18.0, 45.0), f(127.0, 98.4, 4, 15.9, 17.5, 61.9), (140.0, 165.0);
    "DN50" "NPS 2" (60.3, 3.6), (60.3, 3.91, 5.54), (76.0, 51.0), 63.5, 38.1, 76.2, f(165.0, 125.0, 4, 18.0, 18.0, 45.0), f(152.4, 120.7, 4, 19.1, 19.1, 63.5), (150.0, 178.0);
    "DN65" "NPS 2 1/2" (76.1, 3.6), (73.0, 5.16, 7.01), (95.0, 64.0), 76.2, 38.1, 88.9, f(185.0, 145.0, 8, 18.0, 18.0, 45.0), f(177.8, 139.7, 4, 19.1, 22.2, 69.9), (170.0, 190.0);
    "DN80" "NPS 3" (88.9, 4.0), (88.9, 5.49, 7.62), (114.0, 76.0), 85.7, 50.8, 88.9, f(200.0, 160.0, 8, 18.0, 20.0, 50.0), f(190.5, 152.4, 4, 19.1, 23.8, 69.9), (180.0, 203.0);
    "DN100" "NPS 4" (114.3, 4.5), (114.3, 6.02, 8.56), (152.0, 102.0), 104.8, 63.5, 101.6, f(220.0, 180.0, 8, 18.0, 20.0, 52.0), f(228.6, 190.5, 8, 19.1, 23.8, 76.2), (190.0, 229.0);
    "DN150" "NPS 6" (168.3, 5.6), (168.3, 7.11, 10.97), (229.0, 152.0), 142.9, 88.9, 139.7, f(285.0, 240.0, 8, 22.0, 22.0, 55.0), f(279.4, 241.3, 8, 22.2, 25.4, 88.9), (210.0, 267.0);
    "DN200" "NPS 8" (219.1, 6.3), (219.1, 8.18, 12.7), (305.0, 203.0), 177.8, 101.6, 152.4, f(340.0, 295.0, 12, 22.0, 24.0, 62.0), f(342.9, 298.5, 8, 22.2, 28.6, 101.6), (230.0, 292.0);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Standard {
    Iso,
    /// Schedule 40, or 80.
    Asme(u32),
    /// PVC-U of PN10, or 16.
    Pvc(u32),
}

/// The range as it comes with Routing.
pub const RANGE: &str = include_str!("../ranges/pvc-u.json");

/// Where Mendy lets the plugin keep files of the user.
pub static KEEP: OnceLock<PathBuf> = OnceLock::new();

/// The range the user changes: codes of the shop, measures of the maker.
pub fn own_range() -> Option<PathBuf> {
    Some(KEEP.get()?.join("ranges").join("pvc-u.json"))
}

/// The sizes of a standard; what is wrong with the file they are read from.
pub fn all(standard: Standard) -> Result<&'static [Size], String> {
    if !matches!(standard, Standard::Pvc(_)) {
        return Ok(SIZES);
    }
    static READ: OnceLock<Result<Vec<Size>, String>> = OnceLock::new();
    let read = || {
        // That of the user first, which updates leave alone.
        let own = own_range().filter(|f| f.is_file());
        let file = own.or_else(|| std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("ranges").join("pvc-u.json"))));
        match file.filter(|f| f.is_file()) {
            Some(f) => std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|t| range(&t)).map_err(|e| format!("{} cannot be used: {e}", f.display())),
            None => range(RANGE),
        }
    };
    READ.get_or_init(read).as_deref().map_err(String::clone)
}

/// The codes of a size, for as long as the program runs. Numbers may be
/// without quotes.
fn codes(v: &Value) -> &'static Value {
    fn texts(v: &Value) -> Value {
        match v {
            Value::Object(m) => m.iter().map(|(k, v)| (k.clone(), texts(v))).collect(),
            Value::String(s) => s.trim().into(),
            Value::Number(n) => n.to_string().into(),
            _ => "".into(),
        }
    }
    Box::leak(Box::new(texts(v)))
}

/// What is odd about the codes: one that stands at two articles.
pub fn doubled(list: &[Size]) -> Vec<String> {
    fn walk(v: &Value, at: String, out: &mut Vec<(String, String)>) {
        match v {
            Value::Object(m) => m.iter().for_each(|(k, v)| walk(v, format!("{at} {k}"), out)),
            v => out.extend(v.as_str().filter(|s| !s.is_empty()).map(|s| (s.to_string(), at))),
        }
    }
    let mut all = vec![];
    list.iter().filter_map(|s| Some((s.dn, s.glue.as_ref()?))).for_each(|(dn, g)| walk(g.codes, dn.into(), &mut all));
    all.sort();
    all.chunk_by(|a, b| a.0 == b.0).filter(|c| c.len() > 1).map(|c| format!("{} is the reference of {}", c[0].0, c.iter().map(|x| x.1.as_str()).collect::<Vec<_>>().join(" and of "))).collect()
}

/// Whether the user has given any codes.
pub fn coded(list: &[Size]) -> bool {
    fn any(v: &Value) -> bool {
        match v {
            Value::Object(m) => m.values().any(any),
            v => v.as_str().is_some_and(|s| !s.is_empty()),
        }
    }
    list.iter().any(|s| s.glue.is_some_and(|g| any(g.codes)))
}

/// A range of glued pipes from its file.
pub fn range(text: &str) -> Result<Vec<Size>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let density = v["density"].as_f64().filter(|d| *d > 0.0).ok_or("density is missing.")?;
    let mut out: Vec<Size> = vec![];
    for r in v["sizes"].as_array().ok_or("sizes are missing.")? {
        // (Kept for as long as the program runs, which is for one answer.)
        let word = |k: &str| r[k].as_str().filter(|s| !s.is_empty()).map(|s| &*Box::leak(s.to_string().into_boxed_str()));
        let name = word("size").ok_or("a size has no name.")?;
        let list = |k: &str, n: usize| -> Result<Vec<f64>, String> {
            let l: Vec<f64> = r[k].as_array().into_iter().flatten().filter_map(Value::as_f64).filter(|x| *x > 0.0).collect();
            if l.len() == n { Ok(l) } else { Err(format!("{k} of {name} needs {n} lengths.")) }
        };
        let one = |k: &str| r[k].as_f64().filter(|x| *x > 0.0).ok_or(format!("{k} of {name} is missing."));
        let od = one("outside")?;
        let pn16 = one("PN16")?;
        let pn10 = if r["PN10"].is_null() { 0.0 } else { one("PN10")? };
        let socket = |k: &str| -> Result<Socket, String> {
            let l = list(k, 3)?;
            if l[1] <= l[0] || l[2] <= od {
                return Err(format!("{k} of {name}: the socket is not deeper than its stop, or not wider than the pipe."));
            }
            Ok(Socket { stop: l[0], mouth: l[1], out: l[2] })
        };
        if 2.0 * pn16.max(pn10) >= od {
            return Err(format!("the wall of {name} is too thick."));
        }
        let flange = word("flange");
        let like = match flange {
            Some(f) => SIZES.iter().find(|s| s.dn == f).ok_or(format!("the flange {f} of {name} is not known."))?,
            None => &SIZES[0],
        };
        let valve = if r["valve"].is_null() { None } else { list("valve", 4)?.try_into().ok() };
        // (Not in the files of users from before there was one.)
        let deep = r["socket"].as_f64().filter(|x| *x > 0.0).unwrap_or((0.6 * od + 23.0).round());
        let glue = Glue { elbow90: socket("elbow90")?, elbow45: socket("elbow45")?, tee: socket("tee")?, rib: one("rib")?, socket: deep, flange, valve, density, codes: codes(&v["ref"][name]) };
        let stop = glue.elbow90.stop;
        out.push(Size { dn: name, nps: name, iso: (od, pn16), asme: (od, pn10, 0.0), long: stop, short: stop, tee: glue.tee.stop, cap: glue.tee.depth(), reducer: glue.rib, pn16: like.pn16, class150: like.class150, valve: (0.0, 0.0), glue: Some(glue) });
    }
    if out.is_empty() { Err("there are no sizes.".into()) } else { Ok(out) }
}

/// A size in its standard.
#[derive(Clone, Copy)]
pub struct Pipe {
    pub size: &'static Size,
    pub standard: Standard,
}

impl Pipe {
    pub fn of(size: &str, standard: Standard) -> Option<Pipe> {
        let size = all(standard).ok()?.iter().find(|s| s.dn.eq_ignore_ascii_case(size.trim()) || s.nps.eq_ignore_ascii_case(size.trim()))?;
        Some(Pipe { size, standard }).filter(|p| p.wall() > 0.0)
    }

    /// The glued pipe whose adapter fits a flange of this size.
    pub fn to_flange(dn: &str, standard: Standard) -> Option<Pipe> {
        let size = all(standard).ok()?.iter().find(|s| s.glue.and_then(|g| g.flange).is_some_and(|f| f.eq_ignore_ascii_case(dn.trim())))?;
        Some(Pipe { size, standard }).filter(|p| p.wall() > 0.0)
    }

    pub fn glue(&self) -> Option<&'static Glue> {
        self.size.glue.as_ref()
    }

    pub fn od(&self) -> f64 {
        match self.standard {
            Standard::Asme(_) => self.size.asme.0,
            _ => self.size.iso.0,
        }
    }

    pub fn wall(&self) -> f64 {
        match self.standard {
            Standard::Iso | Standard::Pvc(16) => self.size.iso.1,
            Standard::Asme(80) => self.size.asme.2,
            Standard::Asme(_) | Standard::Pvc(_) => self.size.asme.1,
        }
    }

    pub fn bore(&self) -> f64 {
        self.od() - 2.0 * self.wall()
    }

    pub fn label(&self) -> &'static str {
        if matches!(self.standard, Standard::Asme(_)) { self.size.nps } else { self.size.dn }
    }

    /// How it is written with its wall.
    pub fn full(&self) -> String {
        match self.standard {
            Standard::Iso => format!("{} {} x {}", self.size.dn, self.od(), self.wall()),
            Standard::Asme(s) => format!("{} Sch {s}", self.size.nps),
            Standard::Pvc(_) => format!("PVC-U {} x {}", self.size.dn, self.wall()),
        }
    }

    /// The size beside a pipe on a drawing.
    pub fn short(&self) -> String {
        match self.standard {
            Standard::Iso => format!("{} {} x {}", self.size.dn, self.od(), self.wall()),
            Standard::Asme(s) => format!("{} Sch {s}", self.size.nps),
            Standard::Pvc(_) => format!("{} {}", self.size.dn, self.rating()),
        }
    }

    /// The shop's code of a fitting for this pipe, to `other` where it has
    /// two sizes: empty if there is none in the range.
    pub fn code(&self, what: &str, other: &str) -> Option<&'static str> {
        let mut v = &self.glue()?.codes[what];
        if !other.is_empty() {
            v = &v[other];
        }
        // One for both pressures, or one for each.
        if v.is_object() {
            v = &v[self.rating()];
        }
        Some(v.as_str().unwrap_or_default())
    }

    pub fn flange(&self) -> &'static Flange {
        if matches!(self.standard, Standard::Asme(_)) { &self.size.class150 } else { &self.size.pn16 }
    }

    pub fn rating(&self) -> &'static str {
        match self.standard {
            Standard::Asme(_) => "Class 150",
            Standard::Pvc(10) => "PN10",
            _ => "PN16",
        }
    }

    pub fn valve(&self) -> f64 {
        if matches!(self.standard, Standard::Asme(_)) { self.size.valve.1 } else { self.size.valve.0 }
    }
}
