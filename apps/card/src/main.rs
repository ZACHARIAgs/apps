//! card: a watch face (`app_features!(FACE)`): the date and the time on a card, a slot in it and two under it. Hold a finger
//! on the face to edit it: a tap on a slot (outlined in dashes) shows the next thing it can hold, the dots below and a tap
//! on the card pick the colour, a tap outside ends it. The always-on frame is the time and the date in grey.
//!
//! The layout, the type and the colours are those of figOS's Card face (Copyright 2026 The figOS Authors, Apache License
//! 2.0, LICENSE-figOS.txt; its sys/face.c), drawn anew here. A frame paints only the boxes that changed.
#![cfg_attr(any(target_os = "none", wp2_sim), no_main, cfg_attr(target_os = "none", no_std))]
#![cfg_attr(not(any(target_os = "none", wp2_sim)), allow(dead_code, unused_imports))]

mod typeface;

use cmf_wp2_app::accent::{self, Accent, Source};
use cmf_wp2_app::{Api, BUTTON, Battery, Event, HEART, PAUSE, RESUME, Steps, TOUCH_DOWN, TOUCH_MOVE, TOUCH_UP, Time};
use cmf_wp2_ui::motion::{cos, ease_out, sin};
use cmf_wp2_ui::{C, ONE, Rgb, SIZE};
use face_kit::{AOD, FACE, ROLL_MS, Row, Strike, paint_box, roll, rolled};
use typeface::{DATE, DIGITS, ICONS_CHIP, ICONS_DISC, ICONS_RING, LINE, TITLE, VALUES};

#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::entry!(run);
// nothing to set it as on the Watch 3 Pro
#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::app_features!(FACE, cmf_wp2_app::MODEL_WP2);
#[cfg(any(target_os = "none", wp2_sim))]
cmf_wp2_app::app_icon!();

/// Host tests only.
#[cfg(not(any(target_os = "none", wp2_sim)))]
fn main() {}

#[derive(Clone, Copy)]
struct Palette {
    accent: Rgb,
    chip: Rgb,
    on_chip: Rgb,
    track: Rgb,
    disc: Rgb,
    ink: Rgb,
    dim: Rgb,
}

/// `c` as the panel shows it without a cast, by figOS's rule (core/theme.c, flat5): every channel on a level all three have,
/// what is nearly grey a grey. Rounded one by one, red and blue land over green and the dark plates turn pink.
const fn panel(c: u32) -> Rgb {
    const fn level(v: u32) -> u8 {
        (8 * ((v * 31 + 127) / 255)) as u8
    }
    let (r, g, b) = (c >> 16, c >> 8 & 255, c & 255);
    let max = if r > g && r > b { r } else if g > b { g } else { b };
    let min = if r < g && r < b { r } else if g < b { g } else { b };
    let grey = level((299 * r + 587 * g + 114 * b) / 1000);
    if max - min <= 12 { Rgb(grey, grey, grey) } else { Rgb(level(r), level(g), level(b)) }
}

const fn palette(c: [u32; 7]) -> Palette {
    let [accent, chip, on_chip, track, disc, ink, dim] = c;
    Palette { accent: panel(accent), chip: panel(chip), on_chip: panel(on_chip), track: panel(track), disc: panel(disc), ink: panel(ink), dim: panel(dim) }
}

/// Lavender, sky, amber, coral, mint, rose. The number is stored: add at the end.
const PALETTES: [Palette; 6] = [
    palette([0xd0bcff, 0x3c3747, 0xeee4fb, 0x3b3840, 0x211f24, 0xf8f2fa, 0xafa9b4]),
    palette([0x90cdff, 0x2e3b46, 0xdceaf9, 0x343a40, 0x1c2024, 0xf1f4f9, 0xa6acb3]),
    palette([0xf2be61, 0x443721, 0xfbe5c6, 0x393939, 0x1f1f1f, 0xfdf2e5, 0xb6a999]),
    palette([0xffb4a6, 0x4c332f, 0xffe2dd, 0x393939, 0x1f1f1f, 0xfff0ee, 0xbca7a3]),
    palette([0x8ad7a7, 0x2c3d32, 0xd9eddd, 0x333b35, 0x1b211d, 0xf0f5ee, 0xa5ada5]),
    palette([0xffb0cf, 0x49333b, 0xffe0ea, 0x393939, 0x1f1f1f, 0xfff0f3, 0xb9a7ac]),
];
/// The colour after them: the watch's own accent, which Ember draws the whole system in.
const SYSTEM: usize = PALETTES.len();
const COLOURS: usize = SYSTEM + 1;

/// The accent as the system draws it now (Ember's loader answers in its soft tones). Lavender on a loader without the
/// setting, and where nobody has chosen an accent and the system has none but the stock's orange.
fn system(api: &Api) -> Palette {
    match Accent::open(api).and_then(|a| a.get()) {
        Ok(s) if (s.source, s.rgb) != (Source::Stock, accent::STOCK) => tones(s.rgb),
        _ => PALETTES[0],
    }
}

/// Which of the watch's named accents each of [`PALETTES`] is ([`accent::COLORS`], from 1): violet, blue, amber, orange,
/// green, pink.
const NAMED: [u8; SYSTEM] = [7, 6, 3, 1, 4, 8];

/// The colours to pick from: the named accents as this watch draws them, so a dot, the face and the system are one colour.
/// Without the setting they are the face's own.
fn offered(api: &Api) -> [Palette; SYSTEM] {
    let mut all = PALETTES;
    if let Ok(a) = Accent::open(api) {
        for (p, n) in all.iter_mut().zip(NAMED) {
            *p = a.color(n).map_or(*p, |c| tones(c.1));
        }
    }
    all
}

/// A palette round any accent (RGB565), its plates and greys tinted about as much as [`PALETTES`]' are.
fn tones(c: u16) -> Palette {
    let accent = Rgb::from565(c);
    let near = |grey: u8, percent: i32| {
        let Rgb(r, g, b) = Rgb(grey, grey, grey).mix(accent, ONE * percent / 100);
        panel(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
    };
    Palette { accent, chip: near(0, 27), on_chip: near(255, 28), track: panel(0x393939), disc: panel(0x1f1f1f), ink: near(250, 6), dim: near(172, 8) }
}
const ERROR: Rgb = panel(0xffb4ab);
const BLACK: Rgb = Rgb(0, 0, 0);

/// What a slot can hold, in the order a tap goes through them. The numbers are stored: add at the end.
const NAMES: [&str; 7] = ["Empty", "Battery", "Seconds", "Day", "Week", "Heart rate", "Steps"];
const HINT: &str = "Tap a slot";
const EMPTY: u8 = 0;
const BATTERY: u8 = 1;
const SECONDS: u8 = 2;
const DAY: u8 = 3;
const WEEK: u8 = 4;
const PULSE: u8 = 5;
const STEPS: u8 = 6;

/// The slots: the chip in the card, the circles left and right under it.
const SLOTS: [(i32, i32); 3] = [(C, 262), (140, 362), (326, 362)];
/// Half the size of a circle.
const HALF: i32 = 42;
/// The outline of the chip while the user edits, half its size.
const CHIP: (i32, i32) = (103, 27);
/// The left edges of the time's digits, the way from one to the next in a pair, their baseline.
const DIGIT: [i32; 4] = [90, 156, 244, 310];
const STEP: i32 = 66;
const BASE: i32 = 223;

/// A part of the screen: x0, y0, x1, y1.
type Area = (i32, i32, i32, i32);
const ALL: Area = (0, 0, SIZE, SIZE);
/// The date and the time: all there is in the always-on frame.
const CLOCK: Area = (88, 100, 380, 229);

const DAYS: [&str; 7] = ["SUN", "MON", "TUE", "WED", "THU", "FRI", "SAT"];
const HOLD_MS: u32 = 500;
const EDIT_MS: u32 = 10_000;
const WAKE_MS: u32 = 600;
const FRAME_MS: u32 = 16;

/// What the user chose, as stored: the slots, then the palette.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Choice {
    slots: [u8; 3],
    palette: u8,
}

impl Choice {
    const DEFAULT: Choice = Choice { slots: [BATTERY, DAY, SECONDS], palette: SYSTEM as u8 };

    fn load(api: &Api) -> Choice {
        let mut b = [0; 4];
        let n = api.load(&mut b);
        Choice::from(&b[..n.clamp(0, 4) as usize])
    }

    fn from(b: &[u8]) -> Choice {
        match *b {
            [x, y, z, palette] if usize::from(x.max(y).max(z)) < NAMES.len() && usize::from(palette) < COLOURS => {
                Choice { slots: [x, y, z], palette }
            }
            _ => Choice::DEFAULT,
        }
    }

    fn holds(&self, what: u8) -> bool {
        self.slots.contains(&what)
    }

    /// Where slot `i` is: one circle alone stands in the middle, but not while the user edits.
    fn place(&self, i: usize, edit: bool) -> (i32, i32) {
        let alone = i > 0 && !edit && (self.slots[1] == EMPTY || self.slots[2] == EMPTY);
        if alone { (C, SLOTS[i].1) } else { SLOTS[i] }
    }

    /// What slot `i` covers.
    fn area(&self, i: usize, edit: bool) -> Area {
        let ((x, y), (w, h)) = (self.place(i, edit), if i == 0 { (90, 22) } else { (HALF, HALF) });
        (x - w - 1, y - h - 1, x + w + 1, y + h + 1)
    }

    /// The tap at (x, y) while editing: the line that says what is there now, `None` outside.
    fn tap(&mut self, x: i32, y: i32) -> Option<&'static str> {
        let slot = (0..3).find(|&i| {
            let ((cx, cy), (w, h)) = (SLOTS[i], if i == 0 { (110, 26) } else { (62, 50) });
            (x - cx).abs() <= w && (y - cy).abs() <= h
        });
        if let Some(i) = slot {
            self.slots[i] = (self.slots[i] + 1) % NAMES.len() as u8;
            return Some(NAMES[usize::from(self.slots[i])]);
        }
        let n = COLOURS as i32;
        let dot = (x - C + DOTS * n / 2).div_euclid(DOTS);
        if y > 412 && (0..n).contains(&dot) {
            self.palette = dot as u8;
        } else if (x - C).abs() <= 158 && (y - 162).abs() <= 74 {
            self.palette = (self.palette + 1) % n as u8;
        } else {
            return None;
        }
        Some(if usize::from(self.palette) == SYSTEM { "System" } else { HINT })
    }
}

/// The palettes' dots stand along the lower edge of the glass, about this far apart.
const DOTS: i32 = 27;
fn dot(i: usize) -> (i32, i32) {
    // 7 degrees from one to the next, the first at the left
    let a = (16384 - (2 * i as i32 + 1 - COLOURS as i32) * 660) as u16;
    (16 * C + (16 * 212 * cos(a) >> 14), 16 * C + (16 * 212 * sin(a) >> 14))
}

/// A number with its unit, without an allocator.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Text {
    b: [u8; 5],
    n: usize,
}

impl Text {
    fn new(n: u32, unit: &str) -> Text {
        let (mut t, mut d) = (Text::default(), 1000);
        while d > 0 {
            if n >= d || d == 1 {
                t.push(b'0' + (n / d % 10) as u8);
            }
            d /= 10;
        }
        unit.bytes().for_each(|c| t.push(c));
        t
    }

    fn push(&mut self, c: u8) {
        self.b[self.n] = c;
        self.n += 1;
    }

    fn str(&self) -> &str {
        core::str::from_utf8(&self.b[..self.n]).unwrap_or("")
    }
}

/// What a slot shows. The slot is painted again when this changes.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Data {
    /// its name in the icons of the typeface; none: the week, which says so
    icon: &'static str,
    /// none: no value
    text: Text,
    /// how full its ring is, of [`ONE`]; `None`: no ring, a disc
    ring: Option<i32>,
    error: bool,
}

/// The days from 1 January to this one, 0 on 1 January.
fn day_of_year(t: &Time) -> i32 {
    let y = i32::from(t.year);
    let leap = i32::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0));
    let m = usize::from(t.month.clamp(1, 12)) - 1;
    [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m] + if m > 1 { leap } else { 0 } + i32::from(t.day) - 1
}

/// The ISO week: the one of its Thursday.
fn week(t: &Time) -> u32 {
    let thursday = day_of_year(t) + 3 - (i32::from(t.weekday) + 6) % 7;
    let y = i32::from(t.year);
    let days = |y: i32| 365 + i32::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0));
    let day = if thursday < 0 { thursday + days(y - 1) } else if thursday >= days(y) { thursday - days(y) } else { thursday };
    (day / 7 + 1) as u32
}

/// What the slots read from.
#[derive(Clone, Copy, Default)]
struct Sensors {
    bat: Option<Battery>,
    /// 0: no reading yet, or off the wrist
    bpm: u32,
    /// `None`: not asked, or a loader without them
    steps: Option<Steps>,
}

impl Sensors {
    fn data(&self, what: u8, t: &Time) -> Data {
        let part = |n: u32, of: u32| Some((n.min(of) * ONE as u32 / of.max(1)) as i32);
        match what {
            BATTERY => {
                let Some(b) = self.bat else { return Data { icon: "b", ring: Some(0), ..Data::default() } };
                let n = u32::from(b.percent.min(100));
                Data { icon: if b.charging { "z" } else { "b" }, text: Text::new(n, "%"), ring: part(n, 100), error: n <= 15 && !b.charging }
            }
            SECONDS => Data { icon: "s", text: Text::new(t.second.into(), ""), ring: part(t.second.into(), 60), error: false },
            DAY => {
                let n = u32::from(t.hour) * 60 + u32::from(t.minute);
                Data { icon: "d", text: Text::new(n * 100 / 1440, "%"), ring: part(n, 1440), error: false }
            }
            WEEK => Data { text: Text::new(week(t), ""), ..Data::default() },
            PULSE if self.bpm > 0 => Data { icon: "h", text: Text::new(self.bpm, ""), ..Data::default() },
            PULSE => Data { icon: "h", ..Data::default() },
            STEPS => {
                let Some(s) = self.steps else { return Data { icon: "w", ring: Some(0), ..Data::default() } };
                let text = if s.today < 10_000 { Text::new(s.today, "") } else { Text::new((s.today / 1000).min(999), "K") };
                Data { icon: "w", text, ring: part(s.today.min(1 << 20), s.goal.min(1 << 20)), error: false }
            }
            _ => Data::default(),
        }
    }
}

/// One moment of the face.
#[derive(Clone, Copy)]
struct Scene<'a> {
    t: Time,
    choice: Choice,
    data: [Data; 3],
    /// the time that rolls out, hour and minute, and how far ([`roll`])
    old: [u8; 2],
    roll: i32,
    /// how much of the rings is there, of [`ONE`]
    fill: i32,
    /// the line over the card while the user edits
    edit: Option<&'static str>,
    ambient: bool,
    /// what [`Choice::palette`] counts: [`PALETTES`] or what is [`offered`], then [`SYSTEM`]
    colours: &'a [Palette; COLOURS],
}

/// The largest value type `s` fits `width` px in.
fn fit(s: &str, width: i32) -> &'static Strike {
    VALUES.iter().find(|t| t.width(s) <= width).unwrap_or(&VALUES[VALUES.len() - 1])
}

fn centred(r: &mut Row, t: &Strike, s: &str, x: i32, y: i32, c: Rgb) {
    r.text(t, s, x - t.width(s) / 2, y, c);
}

/// "--": no value.
fn dashes(r: &mut Row, x: i32, y: i32, c: Rgb) {
    for x in [x - 12, x + 2] {
        r.round(x, y - 2, 10, 4, 2, c);
    }
}

/// A dash of an outline: two points, 1/16 px.
type Dash = [i16; 4];
const RING_DASHES: usize = 24;
const CHIP_DASHES: usize = 26;

/// The dashes round a circle.
fn round_circle((x, y): (i32, i32)) -> [Dash; RING_DASHES] {
    const R: i32 = 16 * HALF + 72;
    core::array::from_fn(|i| {
        let at = |half: usize| {
            let a = (half * 65536 / (2 * RING_DASHES)) as u16;
            [(16 * x - 8 + (R * cos(a) >> 14)) as i16, (16 * y - 8 + (R * sin(a) >> 14)) as i16]
        };
        let ([x0, y0], [x1, y1]) = (at(2 * i), at(2 * i + 1));
        [x0, y0, x1, y1]
    })
}

/// The dashes round the chip.
fn round_chip() -> [Dash; CHIP_DASHES] {
    let ((x, y), r) = ((16 * C - 8, 16 * SLOTS[0].1 - 8), 16 * CHIP.1);
    // the straight part, half a circle, and the way round from the left end of the upper line, clockwise
    let (line, arc) = (32 * (CHIP.0 - CHIP.1), r * 355 / 113);
    let point = |u: i32| {
        let u = u % (2 * (line + arc));
        let (side, u) = if u < line + arc { (1, u) } else { (-1, u - line - arc) };
        let (dx, dy) = if u < line {
            (u - line / 2, -r)
        } else {
            let a = ((u - line) * 32768 / arc) as u16;
            (line / 2 + (r * sin(a) >> 14), -(r * cos(a) >> 14))
        };
        [(x + side * dx) as i16, (y + side * dy) as i16]
    };
    let step = 2 * (line + arc) / CHIP_DASHES as i32;
    core::array::from_fn(|i| {
        let u = i as i32 * step;
        let ([x0, y0], [x1, y1]) = (point(u), point(u + step * 11 / 20));
        [x0, y0, x1, y1]
    })
}

impl Scene<'_> {
    fn palette(&self, i: usize) -> &Palette {
        &self.colours[i]
    }

    /// Paints `area` of the face. The caller shows it.
    fn paint(&self, api: &Api, area: Area) {
        let (t, p) = (&self.t, self.palette(self.choice.palette.into()));
        // the date: the day and its number in a chip, 10 px apart
        let (day, number) = (DAYS[usize::from(t.weekday % 7)], Text::new(t.day.into(), ""));
        let (dw, nw) = (DATE.width(day), DATE.width(number.str()) + 16);
        let left = C - (dw + 10 + nw) / 2;
        let chip = left + dw + 10;
        let date = |r: &mut Row, ink: Rgb, on_chip: Rgb| {
            r.text(&DATE, day, left, 120, ink);
            r.text(&DATE, number.str(), chip + 8, 120, on_chip);
        };
        let time = |r: &mut Row, c: Rgb| {
            rolled(r, &DIGITS, self.old[0], t.hour, self.roll, DIGIT[0], BASE, STEP, 33, c);
            rolled(r, &DIGITS, self.old[1], t.minute, self.roll, DIGIT[2], BASE, STEP, 33, c);
            for y in [177, 216] {
                r.disc(16 * C, 16 * y, 124, c, ONE);
            }
        };
        if self.ambient {
            return paint_box(api, area, BLACK, |r| {
                date(r, Rgb(110, 110, 110), Rgb(110, 110, 110));
                time(r, Rgb(150, 150, 150));
            });
        }
        let edit = self.edit.is_some();
        let outlines = edit.then(|| (round_chip(), round_circle(SLOTS[1]), round_circle(SLOTS[2])));
        paint_box(api, area, BLACK, |r| {
            r.round(75, 88, 316, 200, 60, p.disc);
            r.round(chip, 102, nw, 36, 10, p.chip);
            date(r, p.ink, p.on_chip);
            time(r, p.ink);
            for i in 0..3 {
                let (_, y0, _, y1) = self.choice.area(i, edit);
                if self.choice.slots[i] == EMPTY || !(y0..y1).contains(&r.y) {
                    continue;
                }
                if i == 0 { self.chip(r, p) } else { self.circle(r, i, p) }
            }
            if let Some((a, b, c)) = &outlines {
                for [x0, y0, x1, y1] in a.iter().chain(b).chain(c).map(|d| d.map(i32::from)) {
                    r.stroke(x0, y0, x1, y1, 48, p.accent, ONE * 4 / 5);
                }
                for i in 0..COLOURS {
                    let (x, y) = dot(i);
                    if i == usize::from(self.choice.palette) {
                        r.disc(x, y, 248, p.ink, ONE);
                        r.disc(x, y, 200, BLACK, ONE);
                    }
                    r.disc(x, y, 144, self.palette(i).accent, ONE);
                    if i == SYSTEM {
                        r.disc(x, y, 72, BLACK, ONE); // hollow: no colour of its own
                    }
                }
                centred(r, &LINE, self.edit.unwrap_or(""), C, 58, p.dim);
            }
        });
    }

    /// The slot in the card: an icon (or what it is) and the value in a pill.
    fn chip(&self, r: &mut Row, p: &Palette) {
        let (d, (x, y)) = (&self.data[0], SLOTS[0]);
        let head = if d.icon.is_empty() { LINE.width(NAMES[usize::from(WEEK)]) } else { 28 };
        let value = if d.text.n > 0 { LINE.width(d.text.str()) } else { 24 };
        let w = 14 + head + 6 + value + 18;
        let left = x - w / 2;
        r.round(left, y - 22, w, 44, 22, p.chip);
        let accent = if d.error { ERROR } else { p.accent };
        if d.icon.is_empty() { r.text(&LINE, NAMES[usize::from(WEEK)], left + 14, y, accent) } else { r.text(&ICONS_CHIP, d.icon, left + 14, y, accent) }
        let at = left + 14 + head + 6;
        if d.text.n > 0 { r.text(&LINE, d.text.str(), at, y, if d.error { ERROR } else { p.ink }) } else { dashes(r, at + 12, y, p.dim) }
    }

    /// The slots under the card: a ring with its value and its icon in the gap, or a disc with the icon over the value.
    fn circle(&self, r: &mut Row, i: usize, p: &Palette) {
        let (d, (x, y)) = (&self.data[i], self.choice.place(i, self.edit.is_some()));
        let accent = if d.error { ERROR } else { p.accent };
        let (at, width) = match d.ring {
            Some(k) => {
                r.gauge(x, y, HALF - 6, 8, k * self.fill / ONE, accent, p.track);
                centred(r, &ICONS_RING, d.icon, x, y + 24, accent);
                (y - 2, 52)
            }
            None => {
                r.round(x - HALF, y - HALF, 2 * HALF, 2 * HALF, HALF, p.disc);
                if d.icon.is_empty() { centred(r, &TITLE, "WEEK", x, y - 15, accent) } else { centred(r, &ICONS_DISC, d.icon, x, y - 19, accent) }
                (y + if d.icon.is_empty() { 11 } else { 15 }, 60)
            }
        };
        if d.text.n > 0 { centred(r, fit(d.text.str(), width), d.text.str(), x, at, p.ink) } else { dashes(r, x, at, p.dim) }
    }

    /// The face as the screen comes on: its rings fill.
    fn wake(&self, api: &Api) -> Option<Event> {
        Scene { fill: 0, ..*self }.paint(api, ALL);
        if self.data[1..].iter().all(|d| d.ring.is_none()) {
            api.show();
            return None;
        }
        play(api, WAKE_MS, |ms| {
            let s = Scene { fill: ease_out((ms * ONE as u32 / WAKE_MS) as i32), ..*self };
            for i in (1..3).filter(|&i| self.data[i].ring.is_some()) {
                s.paint(api, self.choice.area(i, false));
            }
        })
    }

    /// The new time rolls in over `old`: only from the first digit that changes on.
    fn turn(&self, api: &Api, old: [u8; 2]) -> Option<Event> {
        play(api, ROLL_MS, |ms| Scene { old, roll: roll(ms), ..*self }.paint(api, rolling(old, [self.t.hour, self.t.minute])))
    }
}

/// Where the digits of `old` and `now` differ.
fn rolling(old: [u8; 2], now: [u8; 2]) -> Area {
    let digits = |[h, m]: [u8; 2]| [h / 10, h % 10, m / 10, m % 10];
    let first = digits(old).iter().zip(digits(now)).position(|(a, b)| *a != b).unwrap_or(3);
    (DIGIT[first] - 2, 142, CLOCK.2, CLOCK.3)
}

/// Plays `f` over `total` ms, its end included. Stops at any event; returns it.
fn play(api: &Api, total: u32, f: impl Fn(u32)) -> Option<Event> {
    let start = api.now();
    let mut e = None;
    while e.is_none() {
        let at = api.now();
        let ms = at.wrapping_sub(start);
        if ms >= total {
            break;
        }
        f(ms);
        api.show();
        // the watch puts no more frames than this on the glass
        e = api.event(FRAME_MS.saturating_sub(api.now().wrapping_sub(at)).max(1));
    }
    f(total);
    api.show();
    e
}

fn run(api: &'static Api) -> i32 {
    api.status_bar(false); // the face is the time
    api.touch_moves(true); // a swipe to the cards is no long press
    let mut choice = Choice::load(api);
    let (mut ambient, mut paused, mut measuring) = (false, false, false);
    let mut sensors = Sensors::default();
    // what is on the screen; `None`: all is to paint, and with `wake` the rings fill
    let mut shown: Option<(Time, [Data; 3])> = None;
    let mut wake = true;
    let mut colours = [PALETTES[0]; COLOURS];
    colours[..SYSTEM].copy_from_slice(&PALETTES);
    // the user picked a colour in this editing: it becomes the watch's accent
    let mut picked = false;
    let mut edit: Option<&'static str> = None;
    // the finger went down here and has not moved; when; when the user last touched the editor
    let (mut down, mut down_at, mut edit_at): (Option<(i32, i32)>, u32, u32) = (None, 0, 0);
    loop {
        let pulse = choice.holds(PULSE) && !ambient && !paused;
        if pulse != measuring {
            measuring = pulse;
            sensors.bpm = 0;
            api.heart_rate(pulse);
        }
        let t = api.time().unwrap_or_default();
        let mut next = None;
        if !paused {
            if wake && !ambient {
                colours[SYSTEM] = system(api); // it changes in an app, not over the face
            }
            let minute = shown.is_none_or(|(w, _)| (w.hour, w.minute) != (t.hour, t.minute));
            if minute && choice.holds(STEPS) && !ambient {
                sensors.steps = api.steps();
            }
            sensors.bat = api.battery();
            let data = choice.slots.map(|what| sensors.data(what, &t));
            let s = Scene { t, choice, data, old: [t.hour, t.minute], roll: ONE, fill: ONE, edit, ambient, colours: &colours };
            match shown.filter(|(w, _)| w.day == t.day) {
                Some(_) if ambient && !minute => {}
                Some(_) if ambient => {
                    s.paint(api, CLOCK);
                    api.show();
                }
                Some((was, old)) => {
                    let changed = |i: &usize| old[*i] != data[*i];
                    if (0..3).any(|i| changed(&i)) {
                        (0..3).filter(changed).for_each(|i| s.paint(api, choice.area(i, edit.is_some())));
                        api.show();
                    }
                    if minute {
                        next = s.turn(api, [was.hour, was.minute]);
                    }
                }
                None if wake && !ambient => next = s.wake(api),
                None => {
                    s.paint(api, ALL);
                    api.show();
                }
            }
            (shown, wake) = (Some((t, data)), false);
        }

        // until the next second or minute, the end of a long press or of the editing, whichever is first
        let now = api.time().unwrap_or_default();
        let rest = 1000 - u32::from(now.millis).min(999);
        let mut wait = if paused {
            u32::MAX
        } else if now.minute != t.minute || !ambient && choice.holds(SECONDS) && now.second != t.second {
            0
        } else if !ambient && choice.holds(SECONDS) {
            rest
        } else {
            (59 - u32::from(now.second).min(59)) * 1000 + rest
        };
        let left = |since: u32, ms: u32| ms.saturating_sub(api.now().wrapping_sub(since));
        if down.is_some() {
            wait = wait.min(left(down_at, HOLD_MS));
        }
        if edit.is_some() {
            wait = wait.min(left(edit_at, EDIT_MS));
        }
        let e = next.or_else(|| api.event(wait));
        if down.is_some() && left(down_at, HOLD_MS) == 0 && !matches!(e, Some(Event { kind: TOUCH_UP | TOUCH_MOVE, .. })) {
            (down, edit, edit_at, shown) = (None, Some(HINT), api.now(), None);
            colours[..SYSTEM].copy_from_slice(&offered(api));
            api.vibrate(400, 180);
            api.event(25);
            api.vibrate(0, 180);
        }
        let mut done = edit.is_some() && left(edit_at, EDIT_MS) == 0;
        if let Some(e) = e {
            let (x, y) = (i32::from(e.x), i32::from(e.y));
            match e.kind {
                BUTTON if edit.is_none() => return 0, // from the Apps menu; as the face the button stays with the watch
                BUTTON => done = true,
                TOUCH_DOWN if edit.is_some() => {
                    let slots = choice.slots;
                    match choice.tap(x, y) {
                        Some(name) => (edit, edit_at, shown) = (Some(name), api.now(), None),
                        None => done = true,
                    }
                    if !done && choice.slots == slots {
                        picked = usize::from(choice.palette) != SYSTEM;
                    }
                }
                TOUCH_DOWN => (down, down_at) = (Some((x, y)), api.now()),
                TOUCH_MOVE if down.is_some_and(|(x0, y0)| (x - x0).abs() + (y - y0).abs() > 24) => down = None,
                TOUCH_UP => down = None,
                HEART if measuring => sensors.bpm = e.delta.max(0) as u32,
                AOD => {
                    (ambient, wake, shown, down) = (e.delta != 0, e.delta == 0, None, None);
                    done = edit.is_some();
                }
                PAUSE => (paused, down, done) = (true, None, edit.is_some()),
                RESUME => (paused, wake, shown) = (false, true, None),
                _ => {}
            }
        }
        if done && edit.take().is_some() {
            // once, as the editing ends: it is a file on the watch. A loader without the setting leaves the colour the face's own
            if picked && Accent::open(api).and_then(|a| a.set(NAMED[usize::from(choice.palette)])).is_ok() {
                choice.palette = SYSTEM as u8;
                colours[SYSTEM] = system(api);
            }
            picked = false;
            colours[..SYSTEM].copy_from_slice(&PALETTES);
            let [x, y, z] = choice.slots;
            api.save(&[x, y, z, choice.palette]);
            shown = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_weeks() {
        let w = |year, month, day, weekday| week(&Time { year, month, day, weekday, ..Time::default() });
        assert_eq!((w(2026, 1, 1, 4), w(2026, 6, 9, 2), w(2026, 12, 31, 4)), (1, 24, 53));
        assert_eq!((w(2027, 1, 1, 5), w(2027, 1, 4, 1)), (53, 1));
        assert_eq!((w(2024, 12, 30, 1), w(2024, 3, 1, 5), w(2023, 1, 1, 0)), (1, 9, 52));
    }

    #[test]
    fn a_tap_goes_round_its_slot_only() {
        let mut c = Choice::DEFAULT;
        for _ in 0..NAMES.len() {
            assert!(c.tap(326, 362).is_some());
        }
        assert_eq!(c, Choice::DEFAULT);
        assert_eq!((c.tap(140, 362), c.tap(233, 262), c.tap(233, 180)), (Some("Week"), Some("Seconds"), Some(HINT)));
        assert_eq!(c, Choice { slots: [SECONDS, WEEK, SECONDS], palette: 0 });
        assert_eq!((c.tap(233, 40), c.tap(233, 362), c.tap(60, 430)), (None, None, None));
    }

    #[test]
    fn a_plate_has_no_cast() {
        for q in PALETTES.iter().copied().chain(accent::COLORS.map(|c| tones(c.1))) {
            for Rgb(r, g, b) in [q.disc, q.track, q.chip, q.ink] {
                assert!(r % 8 + g % 8 + b % 8 == 0);
            }
            let Rgb(r, g, b) = q.disc;
            assert!(r == g && g == b);
        }
    }

    #[test]
    fn the_system_accent_is_drawn_as_it_is() {
        // Ember's soft tones, and the palette of other firmware
        let ember = [0xFDB0, 0xB63F, 0xB577, 0xE6FD, 0xFD54, 0xF6B1, 0xB778, 0xAEBF, 0xD63F, 0xFDDA];
        for c in ember.into_iter().chain(accent::COLORS.map(|c| c.1)) {
            assert_eq!(tones(c).accent.rgb565(), c, "{c:#x}");
            let Rgb(r, g, b) = tones(c).chip;
            assert_eq!(r == g && g == b, matches!(c, 0xB577 | 0xE6FD), "{c:#x}: a grey chip is for the two neutral accents");
        }
    }

    #[test]
    fn a_tap_on_a_dot_is_its_colour() {
        for i in 0..COLOURS {
            let (x, y) = dot(i);
            let mut c = Choice { palette: 6 - i as u8, ..Choice::DEFAULT };
            assert_eq!((c.tap(x / 16, y / 16), c.palette), (Some(if i == SYSTEM { "System" } else { HINT }), i as u8));
        }
    }

    #[test]
    fn a_stored_choice_from_elsewhere_is_no_index_out_of_range() {
        for b in [&[1, 2, 7, 0][..], &[1, 2, 3, 7], &[1, 2, 3]] {
            assert_eq!(Choice::from(b), Choice::DEFAULT);
        }
        assert_eq!(Choice::from(&[0, 5, 4, 3]), Choice { slots: [0, 5, 4], palette: 3 });
    }

    #[test]
    fn values_fit_their_circle() {
        let t = |n, u| Text::new(n, u).str().to_string();
        assert_eq!([t(0, "%"), t(7, ""), t(40, ""), t(100, "%"), t(9876, "")], ["0%", "7", "40", "100%", "9876"]);
        for s in ["100%", "9999", "999K", "10K", "59"] {
            assert!(fit(s, 52).width(s) <= 52, "{s}: {}", fit(s, 52).width(s));
        }
    }

    #[test]
    fn every_letter_is_baked() {
        let has = |t: &Strike, s: &str| s.bytes().all(|c| c == b' ' || t.glyphs.iter().any(|g| g.code == c));
        assert!(NAMES.iter().chain(&[HINT, "System", "0123456789%K"]).all(|s| has(&LINE, s)));
        assert!(DAYS.iter().chain(&["0123456789"]).all(|s| has(&DATE, s)) && has(&TITLE, "WEEK"));
        assert!(VALUES.iter().all(|t| has(t, "0123456789%K")));
        assert!(has(&ICONS_RING, "bzsdw") && has(&ICONS_CHIP, "bzsdwh") && has(&ICONS_DISC, "h"));
    }

    #[test]
    fn only_the_digits_that_change_roll() {
        assert_eq!(rolling([10, 8], [10, 9]).0, DIGIT[3] - 2);
        assert_eq!(rolling([10, 9], [10, 10]).0, DIGIT[2] - 2);
        assert_eq!((rolling([10, 59], [11, 0]).0, rolling([23, 59], [0, 0]).0), (DIGIT[1] - 2, DIGIT[0] - 2));
    }

    #[test]
    fn dashes_go_all_the_way_round() {
        // a dash and the gap after it, the last one's up to the first
        let steps = |d: &[Dash]| -> Vec<f64> {
            let far = |a: &[i16], b: &[i16]| f64::from(a[0] - b[0]).hypot(f64::from(a[1] - b[1]));
            (0..d.len()).flat_map(|i| [far(&d[i][..2], &d[i][2..]), far(&d[i][2..], &d[(i + 1) % d.len()][..2])]).collect()
        };
        for (i, s) in [steps(&round_chip()), steps(&round_circle(SLOTS[1]))].iter().enumerate() {
            for half in 0..2 {
                let of = || s.iter().skip(half).step_by(2);
                let (lo, hi) = (of().cloned().fold(f64::MAX, f64::min), of().cloned().fold(0.0, f64::max));
                assert!(hi - lo < 16.0 && lo > 64.0, "outline {i}: {lo} to {hi}");
            }
        }
    }
}
