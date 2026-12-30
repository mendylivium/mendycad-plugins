//! Sizes of pipes and fittings, mm.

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
}

/// Outside, bolt circle, holes and their size, thickness, length through the hub.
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
        pub const SIZES: &[Size] = &[$(Size { dn: $dn, nps: $nps, iso: $iso, asme: $asme, long: $elbow.0, short: $elbow.1, tee: $tee, cap: $cap, reducer: $red, pn16: $pn, class150: $cl, valve: $valve }),*];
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
}

/// A size in its standard.
#[derive(Clone, Copy)]
pub struct Pipe {
    pub size: &'static Size,
    pub standard: Standard,
}

impl Pipe {
    pub fn of(size: &str, standard: Standard) -> Option<Pipe> {
        let size = SIZES.iter().find(|s| s.dn.eq_ignore_ascii_case(size.trim()) || s.nps.eq_ignore_ascii_case(size.trim()))?;
        Some(Pipe { size, standard })
    }

    pub fn od(&self) -> f64 {
        match self.standard {
            Standard::Iso => self.size.iso.0,
            Standard::Asme(_) => self.size.asme.0,
        }
    }

    pub fn wall(&self) -> f64 {
        match self.standard {
            Standard::Iso => self.size.iso.1,
            Standard::Asme(80) => self.size.asme.2,
            Standard::Asme(_) => self.size.asme.1,
        }
    }

    pub fn bore(&self) -> f64 {
        self.od() - 2.0 * self.wall()
    }

    pub fn label(&self) -> &'static str {
        if self.standard == Standard::Iso { self.size.dn } else { self.size.nps }
    }

    /// How it is written with its wall.
    pub fn full(&self) -> String {
        match self.standard {
            Standard::Iso => format!("{} {} x {}", self.size.dn, self.od(), self.wall()),
            Standard::Asme(s) => format!("{} Sch {s}", self.size.nps),
        }
    }

    pub fn flange(&self) -> &'static Flange {
        if self.standard == Standard::Iso { &self.size.pn16 } else { &self.size.class150 }
    }

    pub fn rating(&self) -> &'static str {
        if self.standard == Standard::Iso { "PN16" } else { "Class 150" }
    }

    pub fn valve(&self) -> f64 {
        if self.standard == Standard::Iso { self.size.valve.0 } else { self.size.valve.1 }
    }
}
