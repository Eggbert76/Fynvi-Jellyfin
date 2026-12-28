use super::*;
use std::{cell::Cell, time::Instant};
pub const CARD_CORNER: i32 = 24;
pub const SMALL_CORNER: i32 = 16;
pub const LOOKS: [(&str, u32, u32, u32, u32); 5] = [
    ("Obsidian", 0x050607, 0x1b1c20, 0xe1e4ed, 0x8992aa),
    ("Aurora", 0x070f14, 0x142630, 0x68ead1, 0xa786ff),
    ("Ember", 0x110c0a, 0x2c211e, 0xffba81, 0xe26c46),
    ("Midnight", 0x060c19, 0x142239, 0x8ed3ff, 0x607bff),
    ("Sakura", 0x120a14, 0x2e1b2c, 0xffaaca, 0xc08aff),
];
thread_local! {static LOOK:Cell<usize>=const{Cell::new(1)};static REDUCE:Cell<bool>=const{Cell::new(false)};static OPAQUE:Cell<bool>=const{Cell::new(false)};}
pub fn opaque() -> bool {
    OPAQUE.get()
}
pub const GLASS_CORNER: i32 = 30;
/// Smoked, light-catching material with an opaque accessibility fallback.
pub unsafe fn glass(d: &Brush, [x, y, w, h]: Box4, corner: i32, hot: bool) {
    if w < 4 || h < 4 {
        return;
    }
    let tone = mix(palette().2, accent(), if hot { 20 } else { 5 });
    let rim = mix(tone, FG, if hot { 32 } else { 19 });
    d.soft_panel(
        [x, y, w, h],
        (if opaque() { 0xff000000 } else { 0xb6000000 }) | rim,
        corner,
    );
    d.soft_panel(
        [x + 1, y + 1, w - 2, h - 2],
        (if opaque() { 0xff000000 } else { 0xdf000000 }) | tone,
        (corner - 2).max(2),
    );
    d.soft_panel(
        [x + corner / 2, y + 2, (w - corner).max(1), 1],
        0x35ffffff,
        1,
    );
}
/// Frost large overlays over the already-composited library. The mpv child
/// cannot be sampled here: playback uses its separate premultiplied overlay.
pub unsafe fn frost(d: &Brush, [x, y, w, h]: Box4, corner: i32) {
    if !opaque() && !d.0.is_null() && w > 8 && h > 8 && w <= 900 && h <= 800 {
        let mem = CreateCompatibleDC(d.0);
        let (sw, sh) = ((w / 14).max(1), (h / 14).max(1));
        if !mem.is_null() {
            let bmp = CreateCompatibleBitmap(d.0, sw, sh);
            if !bmp.is_null() {
                let prev = SelectObject(mem, bmp);
                SetStretchBltMode(mem, HALFTONE);
                if StretchBlt(mem, 0, 0, sw, sh, d.0, x, y, w, h, SRCCOPY) != 0 {
                    let saved = SaveDC(d.0);
                    let clip = CreateRoundRectRgn(x, y, x + w + 1, y + h + 1, corner, corner);
                    ExtSelectClipRgn(d.0, clip, RGN_AND);
                    SetStretchBltMode(d.0, HALFTONE);
                    StretchBlt(d.0, x, y, w, h, mem, 0, 0, sw, sh, SRCCOPY);
                    RestoreDC(d.0, saved);
                    DeleteObject(clip);
                }
                SelectObject(mem, prev);
                DeleteObject(bmp);
            }
            DeleteDC(mem);
        }
    }
    glass(d, [x, y, w, h], corner, false);
}
pub fn reduced() -> bool {
    REDUCE.get()
}
pub fn apply(v: &Value) {
    let i = v["theme"].as_u64().unwrap_or(match num(v, "colour") {
        3 => 2,
        4 => 4,
        2 => 3,
        _ => 1,
    }) as usize
        % 5;
    LOOK.set(i);
    REDUCE.set(v["reduce"] == true);
    OPAQUE.set(v["opaque"] == true);
    set_accent(v["colour"].as_u64().unwrap_or(0) as usize);
}
pub fn palette() -> (&'static str, u32, u32, u32, u32) {
    LOOKS[LOOK.get()]
}
pub fn tone(c: u32) -> u32 {
    let p = palette();
    match c {
        BG => p.1,
        PANEL | 0x202937 | 0x10151e | 0x10151f => p.2,
        _ => c,
    }
}
pub fn mix(a: u32, b: u32, f: u32) -> u32 {
    let m = |s: u32| ((((a >> s) & 255) * (100 - f) + ((b >> s) & 255) * f) / 100) << s;
    m(16) | m(8) | m(0)
}
#[derive(Default)]
pub struct Effects {
    pub notice: Option<(String, Instant)>,
    pub startup: Option<Instant>,
    pub transition: Option<Instant>,
    pub pulse: Option<Instant>,
    pub hovered: Option<(Value, Instant, Box4)>,
    pub inline: preview::Preview,
    pub last_id: String,
    pub logo: Option<Instant>,
    pub glows: std::collections::HashMap<String, u32>,
}
impl Effects {
    pub fn toast(&mut self, s: &str) {
        self.notice = Some((s.to_owned(), Instant::now()));
    }
    pub fn tick(&mut self, busy: bool) -> bool {
        let mut changed = false;
        for (time, duration) in [
            (&mut self.startup, 680),
            (&mut self.transition, 300),
            (&mut self.logo, 650),
        ] {
            if time.is_some() {
                changed = true;
                if reduced() || time.unwrap().elapsed().as_millis() >= duration {
                    *time = None;
                }
            }
        }
        if let Some((_, t)) = &self.notice {
            let age = t.elapsed().as_millis();
            if age >= 2600 {
                self.notice = None;
                changed = true;
            } else if !reduced() && (age < 300 || age > 2300) {
                changed = true;
            }
        }
        if busy && !reduced() && self.pulse.is_none_or(|t| t.elapsed().as_millis() > 60) {
            self.pulse = Some(Instant::now());
            changed = true;
        }
        changed
    }
    pub unsafe fn finish(&self, d: &Brush, w: i32, h: i32) {
        if let Some(t) = self.transition {
            let v = (1. - t.elapsed().as_secs_f32() / 0.30).clamp(0., 1.);
            let c = ((v * v * 185.) as u32) << 24 | palette().1;
            d.wash([0, 78, w, h - 78], c, c, true);
        }
        if let Some((s, t)) = &self.notice {
            let age = t.elapsed().as_secs_f32();
            let dy = if reduced() {
                0
            } else {
                (90. * (1. - (age.min(2.6 - age) / 0.26).clamp(0., 1.)).powi(2)) as i32
            };
            let y = h - 90 + dy;
            d.panel(
                [w / 2 - 161, y - 1, 322, 52],
                mix(palette().2, accent(), 38),
                52,
            );
            glass(d, [w / 2 - 160, y, 320, 50], 50, false);
            d.glyph([w / 2 - 142, y, 36, 50], 0xe73e, 17, accent());
            d.label([w / 2 - 106, y, 248, 50], s, 16, FG, true, true);
        }
    }
}
pub unsafe fn splash(d: &Brush, w: i32, h: i32, t: Instant) {
    let p = palette();
    let f = (t.elapsed().as_secs_f32() / 0.60).min(1.);
    d.wash(
        [0, 0, w, h],
        0xff000000 | mix(p.1, p.4, 15),
        0xff000000 | p.1,
        true,
    );
    let x = w / 2 - 42;
    let y = h / 2 - 69;
    for (i, (r, color)) in [
        ([x, y, 15, 72], accent()),
        ([x + 23, y, 61, 15], mix(accent(), p.4, 50)),
        ([x + 23, y + 29, 42, 15], p.4),
    ]
    .into_iter()
    .enumerate()
    {
        let a = ((f - i as f32 * 0.1) * 2.).clamp(0., 1.);
        if a > 0. {
            d.panel(r, mix(p.1, color, (a * 100.) as u32), 15);
        }
    }
    d.label(
        [0, h / 2 + 26, w, 48],
        "F Y N V I",
        29,
        mix(p.1, FG, (100. * f) as u32),
        true,
        true,
    );
}
pub unsafe fn themes(u: &mut Ui, d: &Brush, x: i32, y: i32, w: i32, h: i32) {
    let step = w / 5;
    for (i, &(name, bg, s, a, b)) in LOOKS.iter().enumerate() {
        let l = x + i as i32 * step;
        let r = [l, y, step - 8, h];
        let active = palette().0 == name;
        d.panel(
            r,
            if active {
                a
            } else if inside(r, u.mouse) {
                DIM
            } else {
                s
            },
            18,
        );
        d.panel([l + 2, y + 2, step - 12, h - 4], bg, 16);
        d.wash(
            [l + 10, y + 10, step - 28, if h >= 100 { 40 } else { 9 }],
            0xff000000 | a,
            0xff000000 | b,
            false,
        );
        d.label(
            [l, y + if h >= 100 { 60 } else { 21 }, step - 8, 30],
            name,
            if h >= 100 { 20 } else { 15 },
            if active { a } else { FG },
            true,
            true,
        );
        u.hits.push((r, Act::Look(i)));
    }
}
pub unsafe fn shimmer(d: &Brush, [x, y, w, h]: Box4) {
    d.panel([x, y, w, h], PANEL, 18);
    if !reduced() {
        let f = (windows_sys::Win32::System::SystemInformation::GetTickCount64() % 1400) as i32;
        let t = x + f * (w + 160) / 1400 - 80;
        let saved = SaveDC(d.0);
        IntersectClipRect(d.0, x + 4, y + 4, x + w - 4, y + h - 4);
        d.wash([t - 80, y, 80, h], 0x00ffffff, 0x12ffffff, false);
        d.wash([t, y, 80, h], 0x12ffffff, 0x00ffffff, false);
        RestoreDC(d.0, saved);
    }
}

pub const SUB_LANGS: [(&str, &str); 7] = [
    ("English", "eng"),
    ("French", "fra"),
    ("German", "deu"),
    ("Spanish", "spa"),
    ("Japanese", "jpn"),
    ("Italian", "ita"),
    ("Any language", ""),
];
pub fn subtitle_language(v: &Value) -> (&'static str, &'static str) {
    SUB_LANGS[num(v, "subtitle_language").rem_euclid(SUB_LANGS.len() as i64) as usize]
}
pub fn home_order_name(v: &Value) -> &'static str {
    ["Resume first", "Episodes first", "Recently added first"]
        [num(v, "home_order").rem_euclid(3) as usize]
}
pub fn home_row(label: &str, config: &Value) -> (bool, i32) {
    let group = match label {
        "Continue watching" => 0,
        "Next up" | "New episodes" => 1,
        s if s.starts_with("Recently added") => 2,
        _ => 3,
    };
    let order = [[0, 1, 2, 3], [1, 0, 2, 3], [1, 2, 0, 3]]
        [num(config, "home_order").rem_euclid(3) as usize];
    let key = ["home_resume", "home_episodes", "home_recent", "home_other"][group];
    (config[key].as_bool().unwrap_or(true), order[group])
}
#[test]
fn home_preferences() {
    assert_eq!(home_row("Continue watching", &json!({})), (true, 0));
    assert_eq!(
        home_row(
            "New episodes",
            &json!({"home_order":1,"home_episodes":false})
        ),
        (false, 0)
    );
    assert_eq!(
        home_row("Recently added movies", &json!({"home_order":2})),
        (true, 0)
    );
}
