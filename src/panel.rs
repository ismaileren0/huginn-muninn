//! Arayüz. Ayrı süreçte açılır; pencere kapanınca bellek tamamen geri verilir,
//! kuşlar çalışmaya devam eder. Görünüm piksel sanatıdır: bütün ölçüler `p`
//! (bir sanat pikseli) katıdır. Huginn taş kulede, Muninn mumlu arşivde yaşar.

use crate::{
    data::{self, en, tr, Data, Note, Task},
    win,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use eframe::egui::*;
use std::time::{Instant, SystemTime};

pub const TITLES: [&str; 3] = ["Huginn", "Muninn", "Huginn & Muninn"];

#[derive(Clone, Copy, PartialEq)]
pub enum View {
    Huginn,
    Muninn,
    Main,
}

const fn hex(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}
const BLACK: Color32 = hex(0x05070b);
const WARN: Color32 = hex(0xf2b866);

/// Bir kuşun dünyasının renkleri.
struct Skin {
    text: Color32,
    dim: Color32,
    accent: Color32,
    accent_hi: Color32,
    accent_lo: Color32,
    /// Düğme ve levha: dolgu, ışık alan kenar, gölge kenar
    slab: [Color32; 3],
    field: Color32,
    /// Levha/parşömen üstündeki yazı
    ink: Color32,
    ink_dim: Color32,
}
const STONE: Skin = Skin {
    text: hex(0xdcefef),
    dim: hex(0x93b3b9),
    accent: hex(0x4fd8d2),
    accent_hi: hex(0xb4fff4),
    accent_lo: hex(0x1f7f84),
    slab: [hex(0x1c2d39), hex(0x3a5965), hex(0x0d1820)],
    field: hex(0x080f16),
    ink: hex(0xdcefef),
    ink_dim: hex(0x93b3b9),
};
const ARCHIVE: Skin = Skin {
    text: hex(0xf0e3f5),
    dim: hex(0xbda6c9),
    accent: hex(0xb98aff),
    accent_hi: hex(0xe6d2ff),
    accent_lo: hex(0x6a3fb0),
    slab: [hex(0x4a2d26), hex(0x82553c), hex(0x27150f)],
    field: hex(0x120911),
    ink: hex(0x3b2416),
    ink_dim: hex(0x6b4a2c),
};
/// Odin'in altını: çizgi, ışık, gölge, zemin
const GOLD: [Color32; 4] = [hex(0xffd23a), hex(0xfff0a0), hex(0xa8700f), hex(0x1c1203)];
const PAPER: [Color32; 3] = [hex(0xdcc39a), hex(0xf5e6c3), hex(0x9c7a50)];

/// 1 sanat pikselinin nokta cinsinden boyu; ekranda hep tam sayı piksele denk gelir.
fn art_pixel(ppp: f32) -> f32 {
    (1.6 * ppp).round().max(1.0) / ppp
}

// ---- çizim yapı taşları ----

fn fill(r: Rect, c: Color32) -> Shape {
    Shape::rect_filled(r, 0.0, c)
}
fn bitmap(at: Pos2, rows: &[&str], c: Color32, p: f32) -> Shape {
    let mut v = vec![];
    for (y, row) in rows.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
            v.push(fill(Rect::from_min_size(at + vec2(x as f32, y as f32) * p, Vec2::splat(p)), c));
        }
    }
    Shape::Vec(v)
}
/// Köşeleri kırık, üstten ışık alan levha.
fn slab(r: Rect, [body, hi, lo]: [Color32; 3], edge: Color32, p: f32) -> Shape {
    let i = r.shrink(p);
    Shape::Vec(vec![
        fill(r.shrink2(vec2(p, 0.0)), edge),
        fill(r.shrink2(vec2(0.0, p)), edge),
        fill(i, body),
        fill(Rect::from_min_size(i.min, vec2(i.width(), p)), hi),
        fill(Rect::from_min_size(i.min, vec2(p, i.height())), hi),
        fill(Rect::from_min_max(pos2(i.left(), i.bottom() - p), i.max), lo),
        fill(Rect::from_min_max(pos2(i.right() - p, i.top()), i.max), lo),
    ])
}
/// Huginn'in görev levhası: taş, kenarında çentikler.
fn tablet(r: Rect, lit: bool, p: f32) -> Shape {
    let mut v = vec![slab(r, STONE.slab, BLACK, p)];
    // Sol kenarda rün oyuğu; bekleyen işte turkuaz yanar.
    let c = if lit { STONE.accent } else { STONE.slab[1] };
    v.push(fill(Rect::from_min_max(r.min + vec2(2.0, 3.0) * p, pos2(r.left() + 3.0 * p, r.bottom() - 3.0 * p)), c));
    for (dx, dy) in [(9.0, 3.0), (15.0, 4.0), (6.0, 5.0)] {
        v.push(fill(Rect::from_min_size(pos2(r.right() - dx * p, r.top() + dy * p), vec2(2.0 * p, p)), STONE.slab[2]));
    }
    Shape::Vec(v)
}
/// Muninn'in notu: iki ucu kıvrık parşömen.
fn scroll(r: Rect, p: f32) -> Shape {
    let [body, hi, lo] = PAPER;
    let edge = hex(0x2a170d);
    let mid = Rect::from_min_max(r.min + vec2(3.0, 3.0) * p, r.max - vec2(3.0, 3.0) * p);
    let mut v = vec![fill(mid.expand2(vec2(p, 0.0)), edge), fill(mid, body)];
    // Yıpranmış kenarlar
    let mut y = mid.top() + 6.0 * p;
    let mut n = 0;
    while y < mid.bottom() - 6.0 * p {
        let x = if n % 2 == 0 { mid.left() } else { mid.right() - p };
        v.push(fill(Rect::from_min_size(pos2(x, y), vec2(p, [2.0, 1.0, 3.0][n % 3] * p)), lo));
        y += [7.0, 11.0, 5.0][n % 3] * p;
        n += 1;
    }
    for top in [r.top(), r.bottom() - 6.0 * p] {
        let roll = Rect::from_min_size(pos2(r.left(), top), vec2(r.width(), 6.0 * p));
        v.push(slab(roll, [body, hi, lo], edge, p));
        for x in [roll.left() + 2.0 * p, roll.right() - 4.0 * p] {
            v.push(fill(Rect::from_min_size(pos2(x, top + 2.0 * p), Vec2::splat(2.0 * p)), lo));
        }
    }
    Shape::Vec(v)
}

const ICON_CLOCK: [&str; 7] = [".###.", "#.#.#", "#.#.#", "#.###", "#...#", "#...#", ".###."];
const ICON_CHECK: [&str; 6] = [".......#", "......##", "#....##.", "##..##..", ".####...", "..##...."];
const ICON_POINT: [&str; 7] = ["...#...", "..#.#..", ".#.#.#.", "#.###.#", ".#.#.#.", "..#.#..", "...#..."];
const ICON_CLOSE: [&str; 7] = ["#.....#", "##...##", ".##.##.", "..###..", ".##.##.", "##...##", "#.....#"];
const ICON_MIN: [&str; 7] = [".......", ".......", ".......", ".......", ".......", "#######", "#######"];
/// Sürükleme tutamağı
const GRIP: [&str; 9] = ["##.##", "##.##", ".....", ".....", "##.##", "##.##", ".....", ".....", "##.##"];
/// Algiz ve Mannaz: bölüm başlıklarının işareti
const RUNES: [[&str; 7]; 2] = [
    ["#.#.#", "#.#.#", ".###.", "..#..", "..#..", "..#..", "..#.."],
    ["#...#", "##.##", "#.#.#", "##.##", "#...#", "#...#", "#...#"],
];

#[derive(Clone, Copy, PartialEq)]
enum Card {
    None,
    /// İlk açılışta kuzgunların hikâyesi
    Story,
    /// "i" düğmesinin açtığı tanıtım kartı
    Info,
}

/// Kenarda sırayla yanan rünler: H U G I N N ve M U N I N N
const GLYPHS: [[&str; 7]; 6] = [
    ["#...#", "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#"],
    ["##...", "#.#..", "#..#.", "#...#", "#...#", "#...#", "#...#"],
    ["#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#"],
    ["..#..", "..#..", "..#..", "..#..", "..#..", "..#..", "..#.."],
    ["..#..", "..#..", "#.#..", ".##..", "..##.", "..#.#", "..#.."],
    ["#...#", "##.##", "#.#.#", "##.##", "#...#", "#...#", "#...#"],
];
const NAMES: [[usize; 6]; 2] = [[0, 1, 2, 3, 4, 4], [5, 1, 4, 3, 4, 4]];

/// Pencerenin çevresindeki ışık: solda Huginn'in turkuazı, sağda Muninn'in moru.
fn aura(w: usize, h: usize, t: f32) -> ColorImage {
    const BAYER: [[f32; 4]; 4] = [[0.0, 8.0, 2.0, 10.0], [12.0, 4.0, 14.0, 6.0], [3.0, 11.0, 1.0, 9.0], [15.0, 7.0, 13.0, 5.0]];
    let m = AURA as usize;
    let mut img = ColorImage::new([w, h], Color32::TRANSPARENT);
    let skin = |x: usize| if x < w / 2 { &STONE } else { &ARCHIVE };
    let tint = |c: Color32, a: f32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (a * 255.0) as u8);
    for y in 0..h {
        let mut x = 0;
        while x < w {
            if (m..h - m).contains(&y) && x == m {
                x = w - m;
            }
            let b = BAYER[y % 4][x % 4] / 16.0;
            let (fx, fy) = (x as f32, y as f32);
            let dx = (m as f32 - fx).max(fx - (w - m - 1) as f32).max(0.0);
            let dy = (m as f32 - fy).max(fy - (h - m - 1) as f32).max(0.0);
            let n = ((fx / 13.0 + t * 0.9).sin() + (fy / 11.0 - t * 1.1).sin() + ((fx + fy) / 7.0 + t * 0.7).sin()) / 3.0;
            let v = 1.0 - dx.hypot(dy) / (AURA * (0.68 + 0.3 * n));
            if v > 0.0 {
                let a = ((v.powf(1.7) * 0.9 * 7.0 + b).floor() / 7.0).min(0.85);
                let s = skin((fx + (b - 0.5) * 24.0).max(0.0) as usize);
                img[(x, y)] = tint(if v > 0.93 { s.accent_hi } else { s.accent }, a);
            }
            x += 1;
        }
    }
    // Kenardan kopup süzülen kıvılcımlar
    for i in 0..44 {
        let seed = (i as f32 * 0.618_034).fract();
        let life = (t * (0.10 + 0.08 * seed) + i as f32 * 0.37).fract();
        let out = 2.0 + life * (AURA - 3.0);
        let sway = (t + i as f32).sin() * 2.0;
        let (x, y) = match i % 4 {
            0 => (seed * w as f32 + sway, AURA - out),
            1 => (seed * w as f32 + sway, h as f32 - AURA + out),
            2 => (AURA - out, seed * h as f32 - life * 14.0),
            _ => (w as f32 - AURA + out, seed * h as f32 - life * 14.0),
        };
        if x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h {
            img[(x as usize, y as usize)] = tint(skin(x as usize).accent_hi, 1.0 - life * life);
        }
    }
    // Yan kenarlarda adlarının rünleri nefes alır gibi yanıp söner
    let step = (h - 2 * m) / 6;
    for (side, name) in NAMES.iter().enumerate() {
        for (n, g) in name.iter().enumerate() {
            let a = (t * 0.8 - n as f32 * 0.4).sin().max(0.0);
            if a < 0.1 {
                continue;
            }
            let x0 = if side == 0 { 4 } else { w - 9 };
            let y0 = m + step * n + step / 2 - 3;
            for (j, row) in GLYPHS[*g].iter().enumerate() {
                for (i, _) in row.bytes().enumerate().filter(|(_, b)| *b == b'#') {
                    img[(x0 + i, y0 + j)] = tint([&STONE, &ARCHIVE][side].accent_hi, (a * 5.0).ceil() / 5.0);
                }
            }
        }
    }
    img
}

/// Büyük parşömen: uçlarında kuzgunların renginde tokalar olan iki rulo.
fn grand_scroll(r: Rect, p: f32) -> Shape {
    let [body, hi, lo] = PAPER;
    let edge = hex(0x2a170d);
    let mid = r.shrink2(vec2(7.0, 5.0) * p);
    let mut v = vec![fill(mid.expand2(vec2(p, 0.0)), edge), fill(mid, body)];
    for (x, w) in [(mid.left(), 2.0), (mid.right() - 2.0 * p, 2.0)] {
        v.push(fill(Rect::from_min_size(pos2(x, mid.top()), vec2(w * p, mid.height())), hex(0xc9ac7e)));
    }
    let (mut y, mut n) = (mid.top() + 12.0 * p, 0);
    while y < mid.bottom() - 12.0 * p {
        let len = [3.0, 1.0, 4.0, 2.0][n % 4];
        let x = if n % 2 == 0 { mid.left() - p } else { mid.right() + p - len * p };
        v.push(fill(Rect::from_min_size(pos2(x, y), vec2(len, [1.0, 2.0, 1.0][n % 3]) * p), lo));
        y += [9.0, 14.0, 6.0, 11.0][n % 4] * p;
        n += 1;
    }
    for top in [r.top(), r.bottom() - 11.0 * p] {
        let roll = Rect::from_min_size(pos2(r.left() + 4.0 * p, top), vec2(r.width() - 8.0 * p, 11.0 * p));
        v.push(slab(roll, [body, hi, lo], edge, p));
        v.push(fill(Rect::from_min_size(roll.min + vec2(p, 7.0 * p), vec2(roll.width() - 2.0 * p, p)), hex(0xc9ac7e)));
        for (x, s) in [(r.left(), &STONE), (r.right() - 9.0 * p, &ARCHIVE)] {
            let cap = Rect::from_min_size(pos2(x, top - p), vec2(9.0, 13.0) * p);
            v.push(slab(cap, [s.accent_lo, s.accent, BLACK], edge, p));
            v.push(fill(Rect::from_center_size(cap.center(), Vec2::splat(3.0 * p)), s.accent_hi));
        }
    }
    Shape::Vec(v)
}

const STORY: [[&str; 4]; 2] = [[
    "Kuzeyin eski masallarında bilge tanrı Odin'in omuzlarında iki kuzgun otururdu. Birinin adı Huginn'di, yani düşünce. Ötekinin adı Muninn'di, yani hafıza.",
    "Her sabah gün doğarken kanat açar, bütün dünyayı dolaşırlardı. Dönünce gördükleri her şeyi Odin'in kulağına fısıldarlardı.",
    "Odin her gün onlar için kaygılanırdı. Huginn'in dönmemesinden korkar, Muninn için daha da çok korkardı. Çünkü insan düşünmeden de, hatırlamadan da yolunu bulamaz.",
    "Şimdi senin ekranına kondular. Huginn yapacaklarını düşünür, vakti gelince haber verir. Muninn olanı biteni saklar, unuttuğunu hatırlatır.",
], [
    "In the old tales of the North, two ravens sat on the shoulders of the wise god Odin. One was called Huginn, which means thought. The other was called Muninn, which means memory.",
    "Every morning at dawn they spread their wings and flew across the whole world. When they came back, they whispered everything they had seen into Odin's ear.",
    "Odin worried about them every day. He feared that Huginn might not return, and he feared even more for Muninn. Without thought or memory, no one can find their way.",
    "Now they have landed on your screen. Huginn thinks about what you plan to do and tells you when it is time. Muninn keeps what has happened and reminds you of what you forgot.",
]];
const ABOUT: [[[(&str, &str); 3]; 2]; 2] = [[
    [
        ("Kimdir?", "Odin'in düşünceyi simgeleyen kuzgunu. Her gün dünyayı dolaşır, haber getirir."),
        ("Ne yapar?", "Görevlerini tutar. Saati gelince uçar, konar ve sana haber verir."),
        ("Nasıl konuşulur?", "Ona tıkla, yapacağını yaz. Saat eklersen hatırlatır."),
    ],
    [
        ("Kimdir?", "Odin'in hafızayı simgeleyen kuzgunu. Odin en çok onun dönmemesinden korkardı."),
        ("Ne yapar?", "Notlarını ve biten işlerini saklar. Huginn'i duymazsan ikinci kez o hatırlatır."),
        ("Nasıl konuşulur?", "Ona tıkla, notunu yaz. Eskileri aramayla bulursun."),
    ],
], [
    [
        ("Who is he?", "Odin's raven of thought. Every day he flies across the world and brings back news."),
        ("What does he do?", "He keeps your tasks. When it is time, he flies up, lands and lets you know."),
        ("How do I talk to him?", "Click him and type what you will do. Add a time to get a reminder."),
    ],
    [
        ("Who is he?", "Odin's raven of memory. Odin feared most that he would not come back."),
        ("What does he do?", "He keeps your notes and finished work. If you miss Huginn, he reminds you again."),
        ("How do I talk to him?", "Click him and write your note. Use search to find old ones."),
    ],
]];

enum Undo {
    Task(Task),
    /// Not ve listedeki eski yeri
    Note(Note, usize),
}

/// Sıralaması kendi içinde değişen kutu grupları. Günler, gün numarasıyla anılır.
const LATE: i64 = i64::MIN;
const NOTES: i64 = i64::MIN + 1;
const DONE: i64 = i64::MAX;

/// Sürüklenen kutu.
struct Drag {
    list: i64,
    id: u64,
    /// İmlecin kutunun üst kenarına uzaklığı
    grab: f32,
    /// Kutunun imleçle birlikte duran yeri
    ghost: Rect,
}

/// Yerinde düzenlenen görev ya da not.
struct Edit {
    id: u64,
    note: bool,
    text: String,
    time: String,
    date: NaiveDate,
    points: u8,
    /// Form yeni açıldı: imleç yazıya gider, kutu görünür alana kayar.
    fresh: bool,
}
impl Edit {
    fn task(t: &Task) -> Self {
        let time = t.time.map_or(String::new(), |h| h.format("%H:%M").to_string());
        Self { id: t.id, note: false, text: t.title.clone(), time, date: t.date, points: t.points, fresh: true }
    }
    fn note(n: &Note) -> Self {
        Self { id: n.id, note: true, text: n.text.clone(), time: String::new(), date: n.created.date(), points: 0, fresh: true }
    }
    fn time_ok(&self) -> bool {
        self.time.trim().is_empty() || data::parse_time(&self.time).is_some()
    }
    fn valid(&self) -> bool {
        !self.text.trim().is_empty() && self.time_ok()
    }
}

struct Panel {
    view: View,
    data: Data,
    seen: Option<SystemTime>,
    error: Option<String>,
    title: String,
    time: String,
    day: i64,
    points: u8,
    /// Zamanlayıcı ayarları açık mı
    timer: bool,
    note: String,
    search: String,
    settings: bool,
    autostart: bool,
    undo: Option<(Undo, Instant)>,
    scenes: [TextureHandle; 2],
    walls: [TextureHandle; 2],
    /// Hikâye parşömeni ve bilgi kartındaki portreler
    faces: [TextureHandle; 2],
    /// Puan tablosu ve puan çubuğunun başı
    odin: [TextureHandle; 2],
    card: Card,
    /// Kartın açıldığı an; açılma hareketi buradan hesaplanır.
    card_at: Option<f64>,
    aura: Option<TextureHandle>,
    aura_t: f32,
    styled: bool,
    focus_input: bool,
    drag: Option<Drag>,
    edit: Option<Edit>,
    /// Bu karede çizilen kutular: grup, kayıt, yer
    rows: Vec<(i64, u64, Rect)>,
    /// Bir sanat pikselinin boyu (nokta)
    p: f32,
}

pub fn run(view: View, anchor: Option<(i32, i32)>) {
    let title = TITLES[match view {
        View::Huginn => 0,
        View::Muninn => 1,
        View::Main => 2,
    }];
    let k = unsafe {
        use windows_sys::Win32::UI::HiDpi::*;
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        GetDpiForSystem() as f32 / 96.0
    };
    let w = win::work_area();
    let (l, t, r, b) = (w.left as f32 / k, w.top as f32 / k, w.right as f32 / k, w.bottom as f32 / k);
    let p = art_pixel(k);
    let size = window_size(view, p, b - t);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/yuz_h.png")).unwrap_or_default();
    // Yerleşim: ana pencere ortada, küçük pencere kuşun hemen üstünde.
    let pos = match (view, anchor) {
        (View::Main, _) | (_, None) => pos2((l + r - size.x) / 2.0, (t + b - size.y) / 2.0),
        (_, Some((x, y))) => pos2(
            (x as f32 / k - size.x / 2.0).clamp(l + 8.0, r - size.x - 8.0),
            (y as f32 / k - size.y - 10.0).clamp(t + 8.0, (b - size.y - 8.0).max(t + 8.0)),
        ),
    };
    let mut vp = ViewportBuilder::default()
        .with_title(title)
        .with_icon(icon)
        .with_inner_size(size)
        .with_position(pos)
        .with_decorations(false)
        .with_transparent(view == View::Main)
        .with_resizable(false);
    if view != View::Main {
        vp = vp.with_always_on_top().with_taskbar(false);
    }
    let opts = eframe::NativeOptions { viewport: vp, ..Default::default() };
    let _ = eframe::run_native(title, opts, Box::new(move |cc| Ok(Box::new(Panel::new(&cc.egui_ctx, view, k)))));
}

/// Ana pencerenin çevresinde ışığa ayrılan saydam pay (sanat pikseli).
const AURA: f32 = 16.0;

fn window_size(view: View, p: f32, room: f32) -> Vec2 {
    let (size, slack) = if view == View::Main { (vec2(550.0, 400.0) + Vec2::splat(2.0 * AURA), 4.0) } else { (vec2(232.0, 340.0), 16.0) };
    vec2(size.x * p, (size.y * p).min(room - slack))
}

fn texture(ctx: &Context, name: &str, png: &[u8], o: TextureOptions) -> TextureHandle {
    let i = eframe::icon_data::from_png_bytes(png).expect("gömülü görsel");
    let img = ColorImage::from_rgba_unmultiplied([i.width as usize, i.height as usize], &i.rgba);
    ctx.load_texture(name, img, o)
}

fn setup_style(ctx: &Context, p: f32) {
    let mut fonts = FontDefinitions::default();
    let list = fonts.families.entry(FontFamily::Proportional).or_default();
    // Piksel yazı tipinde olmayan karakterler Segoe UI'dan gelir.
    if let Ok(b) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        fonts.font_data.insert("yedek".into(), FontData::from_owned(b).into());
        list.insert(0, "yedek".into());
    }
    fonts.font_data.insert("piksel".into(), FontData::from_static(include_bytes!("../assets/kuzgun-pixel.ttf")).into());
    list.insert(0, "piksel".into());
    ctx.set_fonts(fonts);
    ctx.set_theme(Theme::Dark);
    // Kenar yumuşatma pikselleri bulandırır.
    ctx.options_mut(|o| {
        o.tessellation_options.feathering = false;
        o.zoom_with_keyboard = false;
    });
    ctx.style_mut(|s| {
        s.spacing.item_spacing = vec2(4.0, 4.0) * p;
        s.spacing.interact_size = vec2(8.0, 11.0) * p;
        s.spacing.scroll = style::ScrollStyle {
            bar_width: 5.0 * p,
            bar_inner_margin: 3.0 * p,
            bar_outer_margin: 0.0,
            handle_min_length: 14.0 * p,
            ..style::ScrollStyle::solid()
        };
        s.interaction.selectable_labels = false;
        #[cfg(debug_assertions)]
        {
            s.debug.show_unaligned = false;
        }
        for k in [TextStyle::Body, TextStyle::Button, TextStyle::Small] {
            s.text_styles.insert(k, FontId::proportional(11.0 * p));
        }
        let v = &mut s.visuals;
        v.menu_corner_radius = CornerRadius::ZERO;
        v.window_fill = BLACK;
        v.window_stroke = Stroke::new(p, STONE.accent_lo);
        v.popup_shadow = Shadow::NONE;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.corner_radius = CornerRadius::ZERO;
            w.expansion = 0.0;
        }
    });
}

/// Arama için: büyük/küçük harf ve i/ı ayrımı yapılmaz, iki dilde de çalışır.
fn fold(s: &str) -> String {
    s.replace(['I', 'İ', 'ı'], "i").to_lowercase()
}

/// Bir kuşun renkleriyle çizen bileşenler.
#[derive(Clone, Copy)]
struct Kit {
    s: &'static Skin,
    /// 0 Huginn, 1 Muninn
    i: usize,
    p: f32,
}
impl Kit {
    fn new(i: usize, p: f32) -> Self {
        Self { s: [&STONE, &ARCHIVE][i], i, p }
    }
    fn apply(&self, ui: &mut Ui) {
        let v = ui.visuals_mut();
        v.extreme_bg_color = self.s.field;
        v.selection.bg_fill = self.s.accent_lo;
        v.selection.stroke = Stroke::new(self.p, self.s.text);
        v.text_cursor.stroke = Stroke::new(self.p, self.s.accent);
        v.widgets.noninteractive.fg_stroke.color = self.s.text;
        for (w, c) in [(&mut v.widgets.inactive, self.s.slab[1]), (&mut v.widgets.hovered, self.s.accent_lo), (&mut v.widgets.active, self.s.accent)] {
            (w.bg_fill, w.weak_bg_fill, w.fg_stroke.color) = (c, c, c);
        }
    }
    fn dim(&self, t: impl Into<String>) -> RichText {
        RichText::new(t).color(self.s.dim)
    }
    fn focus_ring(&self, ui: &Ui, r: &Response) {
        if r.has_focus() {
            ui.painter().rect_stroke(r.rect.expand(self.p), 0.0, Stroke::new(self.p, self.s.accent_hi), StrokeKind::Inside);
        }
    }
    fn button(&self, ui: &mut Ui, label: &str, primary: bool, enabled: bool) -> Response {
        let (p, s) = (self.p, self.s);
        let text = if primary { BLACK } else { s.text };
        let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(11.0 * p), if enabled { text } else { s.slab[1] });
        let size = vec2((g.size().x / p).ceil() + 11.0, 17.0) * p;
        let (r, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
        let down = resp.is_pointer_button_down_on();
        let mut c = if primary { [s.accent, s.accent_hi, s.accent_lo] } else { s.slab };
        if enabled && resp.hovered() {
            c[0] = if primary { s.accent_hi } else { s.slab[1] };
        }
        if down {
            c.swap(1, 2);
        }
        let r = Rect::from_min_size(r.min, size);
        ui.painter().add(slab(r, c, BLACK, p));
        let at = r.min + vec2(6.0, 3.0 + if down { 1.0 } else { 0.0 }) * p;
        ui.painter().galley(at, g, text);
        self.focus_ring(ui, &resp);
        if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp }
    }
    /// Levha üstündeki küçük, çerçevesiz eylem.
    fn link(&self, ui: &mut Ui, t: &str) -> Response {
        let r = ui.add(Label::new(RichText::new(t).color(self.s.ink_dim)).sense(Sense::click()));
        if r.hovered() || r.has_focus() {
            ui.painter().add(fill(Rect::from_min_size(r.rect.left_bottom() - vec2(0.0, self.p), vec2(r.rect.width(), self.p)), self.s.ink));
        }
        r.on_hover_cursor(CursorIcon::PointingHand)
    }
    fn check(&self, ui: &mut Ui, on: bool, name: &str) -> bool {
        let p = self.p;
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(13.0 * p), Sense::click());
        resp.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, name));
        let s = self.s;
        // Çukur görünsün diye ışık alttan gelir.
        let body = if on { s.accent_lo } else { s.field };
        let rim = if resp.hovered() || on { s.accent } else { s.slab[1] };
        ui.painter().add(slab(r, [body, s.slab[2], rim], rim, p));
        if on {
            ui.painter().add(bitmap(r.min + vec2(3.0, 4.0) * p, &ICON_CHECK, s.accent_hi, p));
        }
        self.focus_ring(ui, &resp);
        resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
    fn field(&self, ui: &mut Ui, text: &mut String, hint: &str, width: f32, rows: usize, color: Color32) -> Response {
        let (p, s) = (self.p, self.s);
        let bg = ui.painter().add(Shape::Noop);
        let hint = RichText::new(hint).color(s.dim);
        let out = Frame::new().inner_margin(Margin::symmetric((5.0 * p) as i8, (3.0 * p) as i8)).show(ui, |ui| {
            let e = if rows > 1 {
                TextEdit::multiline(text).desired_rows(rows).return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            } else {
                TextEdit::singleline(text)
            };
            ui.add(e.hint_text(hint).frame(false).margin(Margin::ZERO).desired_width(width - 10.0 * p).text_color(color))
        });
        let rim = if out.inner.has_focus() { s.accent } else { s.slab[1] };
        ui.painter().set(bg, slab(out.response.rect, [s.field, BLACK, s.field], rim, p));
        out.inner
    }
    /// Rün, başlık ve satır sonuna uzanan süs çizgisi.
    fn section(&self, ui: &mut Ui, t: &str, c: Color32) {
        let p = self.p;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(5.0, 11.0) * p, Sense::hover());
            ui.painter().add(bitmap(r.min + vec2(0.0, 2.0) * p, &RUNES[self.i], c, p));
            ui.label(RichText::new(t).color(c));
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 11.0 * p), Sense::hover());
            let (len, step) = [(5.0, 8.0), (1.0, 3.0)][self.i];
            let mut x = r.left();
            while x + len * p <= r.right() {
                ui.painter().add(fill(Rect::from_min_size(pos2(x, r.top() + 5.0 * p), vec2(len, 1.0) * p), self.s.slab[1]));
                x += step * p;
            }
        });
    }
    /// Kaydırılan satırın zemini: Huginn'de taş, Muninn'de parşömen.
    /// Sol kenarı boydan boya tutma yeridir; kutunun yerini ve tutamağı döner.
    fn row(&self, ui: &mut Ui, lit: bool, grip: Id, held: bool, add: impl FnOnce(&mut Ui)) -> (Rect, Response) {
        let p = self.p;
        let bg = ui.painter().add(Shape::Noop);
        let m = |v: f32| (v * p) as i8;
        let margin = if self.i == 0 {
            Margin { left: m(14.0), right: m(5.0), top: m(4.0), bottom: m(4.0) }
        } else {
            Margin { left: m(14.0), right: m(8.0), top: m(8.0), bottom: m(8.0) }
        };
        let r = Frame::new().inner_margin(margin).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0 * p;
            ui.set_width(ui.available_width());
            add(ui)
        });
        let r = r.response.rect;
        ui.painter().set(bg, if self.i == 0 { tablet(r, lit, p) } else { scroll(r, p) });
        let edge = if self.i == 0 { 0.0 } else { 6.0 };
        let strip = Rect::from_min_max(r.min + vec2(0.0, edge * p), pos2(r.left() + 13.0 * p, r.bottom() - edge * p));
        let resp = ui.interact(strip, grip, Sense::drag());
        let at = pos2(r.left() + 5.0 * p, r.top() + ((r.height() / p - GRIP.len() as f32) / 2.0).round() * p);
        let hot = held || resp.hovered();
        let c = match (self.i, hot) {
            (0, true) => self.s.accent_hi,
            (0, false) => self.s.slab[1].lerp_to_gamma(self.s.ink_dim, 0.8),
            (_, true) => hex(0x5b2f9e),
            _ => hex(0x84623c),
        };
        ui.painter().add(bitmap(at, &GRIP, c, p));
        let resp = if held { resp } else { resp.on_hover_text(tr("Sürükleyip sırala", "Drag to reorder")) };
        (r, resp.on_hover_and_drag_cursor(if held { CursorIcon::Grabbing } else { CursorIcon::Grab }))
    }
}

/// Odin'in parlak sarı puan çubuğu: 10 ile 50 arası, beşer beşer.
fn score_bar(ui: &mut Ui, p: f32, head: &TextureHandle, v: &mut u8, id: &str) -> Response {
    let (lo, hi) = (*data::POINTS.start() as f32, *data::POINTS.end() as f32);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0 * p), Sense::hover());
    let resp = ui.interact(r, ui.id().with(id), Sense::click_and_drag());
    let bar = Rect::from_min_max(r.min + vec2(28.0, 13.0) * p, pos2(r.right() - 2.0 * p, r.top() + 26.0 * p));
    let (x0, x1) = (bar.left() + 22.0 * p, bar.right() - 16.0 * p);
    if let Some(at) = resp.interact_pointer_pos() {
        let t = ((at.x - x0) / (x1 - x0)).clamp(0.0, 1.0);
        *v = ((lo + t * (hi - lo)) / 5.0).round() as u8 * 5;
    }
    let x = |n: f32| r.left() + ((x0 + (n - lo) / (hi - lo) * (x1 - x0) - r.left()) / p).round() * p;
    let paint = ui.painter();
    let px = |x: f32, y: f32, w: f32, h: f32, c| fill(Rect::from_min_size(pos2(x, y), vec2(w, h) * p), c);
    // Gövde: iki parlak çizgi arasında koyu kehribar yuva
    let wide = bar.width() / p;
    paint.add(fill(bar, GOLD[3]));
    let now = x(*v as f32);
    let hot = resp.hovered() || resp.dragged();
    let full = Rect::from_min_max(bar.min + vec2(0.0, 3.0) * p, pos2(now, bar.bottom() - 3.0 * p));
    paint.add(fill(full, hex(0xe0a21c)));
    paint.add(fill(Rect::from_min_size(full.min, vec2(full.width(), 2.0 * p)), GOLD[0]));
    for (y, c) in [(0.0, GOLD[0]), (1.0, GOLD[0]), (2.0, GOLD[2]), (10.0, GOLD[2]), (11.0, GOLD[0]), (12.0, GOLD[0])] {
        paint.add(px(bar.left(), bar.top() + y * p, wide, 1.0, c));
    }
    // Sağ uçtaki kırık başlık
    for (dx, y, h) in [(-3.0, -2.0, 4.0), (-1.0, 0.0, 4.0), (1.0, 3.0, 7.0), (-1.0, 9.0, 4.0), (-3.0, 11.0, 4.0)] {
        paint.add(px(bar.right() + (dx - 1.0) * p, bar.top() + y * p, 2.0, h, GOLD[0]));
    }
    let label = |n: u8, c| {
        let g = paint.layout_no_wrap(n.to_string(), FontId::proportional(11.0 * p), c);
        let at = pos2(x(n as f32) - (g.size().x / p / 2.0).floor() * p, r.top() + 27.0 * p);
        paint.galley(at, g, c);
    };
    for n in (10..=50).step_by(10) {
        paint.add(px(x(n as f32), bar.top() + 3.0 * p, 1.0, 9.0, GOLD[0]));
        paint.add(px(x(n as f32) - p, bar.top() + 6.0 * p, 3.0, 2.0, GOLD[0]));
        if n != *v {
            label(n, hex(0xc08a24));
        }
    }
    label(*v, GOLD[1]);
    // Seçilen yerdeki parlak taş
    for (d, h) in [(0.0f32, 15.0f32), (1.0, 11.0), (2.0, 7.0), (3.0, 3.0)] {
        for d in [-d, d] {
            paint.add(px(now + d * p, bar.top() + (6.5 - h / 2.0).round() * p, 1.0, h, if hot || d == 0.0 { GOLD[1] } else { GOLD[0] }));
        }
    }
    let g = paint.layout_no_wrap(format!("{}: {v}", tr("ODİN PUANI", "ODIN POINTS")), FontId::proportional(11.0 * p), GOLD[0]);
    paint.galley(pos2(bar.left() + 14.0 * p, r.top()), g, GOLD[0]);
    let size = Vec2::from(head.size().map(|n| n as f32)) * p;
    paint.image(head.id(), Rect::from_min_size(r.min, size), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    resp.widget_info(|| WidgetInfo::slider(true, *v as f64, "puan"));
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

impl Panel {
    /// `ppp`: ekran ölçeği. Pencere açılmadan egui bunu bilmez, o yüzden dışarıdan gelir.
    fn new(ctx: &Context, view: View, ppp: f32) -> Self {
        let p = art_pixel(ppp);
        setup_style(ctx, p);
        let big = view == View::Main;
        let (h, m): (&[u8], &[u8]) = if big {
            (include_bytes!("../assets/ui/h_buyuk.png"), include_bytes!("../assets/ui/m_buyuk.png"))
        } else {
            (include_bytes!("../assets/ui/h_kucuk.png"), include_bytes!("../assets/ui/m_kucuk.png"))
        };
        let (near, tile) = (TextureOptions::NEAREST, TextureOptions::NEAREST_REPEAT);
        let mut s = Self {
            view,
            data: Data::default(),
            seen: None,
            error: None,
            title: String::new(),
            time: String::new(),
            day: 0,
            points: *data::POINTS.start(),
            timer: false,
            note: String::new(),
            search: String::new(),
            settings: std::env::args().nth(2).as_deref() == Some("ayarlar"),
            autostart: win::autostart(),
            undo: None,
            scenes: [texture(ctx, "h", h, near), texture(ctx, "m", m, near)],
            walls: [
                texture(ctx, "tas", include_bytes!("../assets/ui/h_doku.png"), tile),
                texture(ctx, "ahsap", include_bytes!("../assets/ui/m_doku.png"), tile),
            ],
            faces: [
                texture(ctx, "hk", include_bytes!("../assets/ui/h_kart.png"), near),
                texture(ctx, "mk", include_bytes!("../assets/ui/m_kart.png"), near),
            ],
            odin: [
                texture(ctx, "odin", include_bytes!("../assets/ui/odin.png"), near),
                texture(ctx, "odin_k", include_bytes!("../assets/ui/odin_kucuk.png"), near),
            ],
            card: Card::None,
            card_at: None,
            aura: None,
            aura_t: 0.0,
            drag: None,
            edit: None,
            rows: vec![],
            styled: false,
            focus_input: !big,
            p,
        };
        s.refresh();
        if big && !s.data.story_seen && s.error.is_none() {
            s.card = Card::Story;
        }
        s
    }

    /// Dosya kuşlar tarafından değiştirildiyse yeniden okur.
    fn refresh(&mut self) {
        let m = std::fs::metadata(data::path()).and_then(|m| m.modified()).ok();
        if m.is_none() || m != self.seen {
            match data::load() {
                Ok(d) => (self.data, self.seen) = (d, m),
                Err(e) => self.error = Some(format!("{}: {e}", tr("Kayıtlar okunamadı", "Could not read your data"))),
            }
        }
    }
    fn change(&mut self, f: impl FnOnce(&mut Data)) -> bool {
        match data::update(f) {
            Ok((d, _)) => {
                self.data = d;
                self.error = None;
                win::tell_core(win::MSG_RELOAD, 0);
                true
            }
            Err(e) => {
                self.error = Some(format!("{}: {e}", tr("Kaydedilemedi", "Could not save")));
                false
            }
        }
    }

    // ---- Düzenleme ----

    fn save_edit(&mut self, e: &Edit, now: NaiveDateTime) -> bool {
        e.valid()
            && self.change(|d| {
                if e.note {
                    d.edit_note(e.id, &e.text);
                } else {
                    d.edit_task(e.id, &e.text, e.date, data::parse_time(&e.time), now);
                    if d.tasks.iter().any(|t| t.id == e.id && t.done.is_none()) {
                        d.set_points(e.id, e.points);
                    }
                }
            })
    }
    /// Başka bir kutu düzenleniyorsa yazılanlar kaybolmasın diye önce o kaydedilir.
    fn start_edit(&mut self, e: Edit, now: NaiveDateTime) {
        if let Some(old) = self.edit.take() {
            self.save_edit(&old, now);
        }
        self.edit = Some(e);
    }
    /// Kutu bu kayıt için düzenleme formuna dönüştüyse true.
    fn edit_form(&mut self, ui: &mut Ui, k: Kit, id: u64, when: bool, now: NaiveDateTime) -> bool {
        let Some(mut e) = self.edit.take_if(|e| e.id == id) else { return false };
        let (p, today) = (self.p, now.date());
        let enter = |ui: &Ui| ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        let (mut save, mut cancel) = (false, false);
        let form = ui.push_id(("duzenle", id), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0 * p;
            let w = ui.available_width();
            let r = k.field(ui, &mut e.text, "", w, if e.note { 2 } else { 1 }, k.s.text);
            if e.fresh {
                r.request_focus();
            }
            save |= (if e.note { r.has_focus() } else { r.lost_focus() }) && enter(ui);
            if when {
                ui.horizontal(|ui| {
                    if k.button(ui, "‹", false, e.date > today).on_hover_text(tr("Önceki gün", "Previous day")).clicked() {
                        e.date -= Duration::days(1);
                    }
                    let near = (-1..2).contains(&(e.date - today).num_days());
                    let name = if near { data::relative_day(e.date, today) } else { data::short_day(e.date) };
                    ui.add_sized([56.0 * p, 17.0 * p], Label::new(RichText::new(name).color(k.s.ink)));
                    if k.button(ui, "›", false, true).on_hover_text(tr("Sonraki gün", "Next day")).clicked() {
                        e.date = (e.date + Duration::days(1)).max(today);
                    }
                    let c = if e.time_ok() { k.s.text } else { WARN };
                    let t = k.field(ui, &mut e.time, tr("Saat", "Time"), 40.0 * p, 1, c);
                    save |= t.lost_focus() && enter(ui);
                });
                if !e.time_ok() {
                    ui.label(RichText::new(tr("Saati 14:30 gibi yaz.", "Write the time like 14:30.")).color(WARN));
                }
            }
            if when && self.data.tasks.iter().any(|t| t.id == id && !t.missed) {
                score_bar(ui, p, &self.odin[1], &mut e.points, "puan_duzenle");
            }
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                save |= k.button(ui, tr("Kaydet", "Save"), true, e.valid()).clicked();
                cancel = k.button(ui, tr("Vazgeç", "Cancel"), false, true).on_hover_text("Esc").clicked();
            });
        });
        if std::mem::take(&mut e.fresh) {
            ui.scroll_to_rect(form.response.rect.expand(8.0 * p), None);
        }
        if !(cancel || save && self.save_edit(&e, now)) {
            self.edit = Some(e);
        }
        true
    }

    // ---- Huginn ----

    fn huginn(&mut self, ui: &mut Ui, now: NaiveDateTime) {
        let k = Kit::new(0, self.p);
        let p = self.p;
        let today = now.date();
        let day = today + Duration::days(self.day);
        let time_ok = self.time.trim().is_empty() || data::parse_time(&self.time).is_some();
        let mut add = false;
        let w = ui.available_width();
        let r = k.field(ui, &mut self.title, tr("Ne yapacaksın?", "What will you do?"), w, 1, k.s.text);
        if self.view != View::Muninn && std::mem::take(&mut self.focus_input) {
            r.request_focus();
        }
        let enter = |ui: &Ui, r: &Response| r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        add |= enter(ui, &r);
        ui.horizontal(|ui| {
            if k.button(ui, "‹", false, self.day > 0).on_hover_text(tr("Önceki gün", "Previous day")).clicked() {
                self.day -= 1;
            }
            let name = if self.day < 2 { data::relative_day(day, today) } else { data::short_day(day) };
            ui.add_sized([56.0 * p, 17.0 * p], Label::new(name));
            if k.button(ui, "›", false, true).on_hover_text(tr("Sonraki gün", "Next day")).clicked() {
                self.day += 1;
            }
            let t = k.field(ui, &mut self.time, tr("Saat", "Time"), 40.0 * p, 1, if time_ok { k.s.text } else { WARN });
            let t = t.on_hover_text(tr("14:30 gibi. Boş bırakırsan hatırlatma olmaz.", "Like 14:30. Leave it empty for no reminder."));
            add |= enter(ui, &t);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add |= k.button(ui, tr("Ekle", "Add"), true, true).clicked());
        });
        if !time_ok {
            ui.label(RichText::new(tr("Saati 14:30 gibi yaz.", "Write the time like 14:30.")).color(WARN));
        }
        // Küçük pencerede yer dar: çubuk yazmaya başlayınca gelir.
        if self.view == View::Main || !self.title.trim().is_empty() {
            let r = score_bar(ui, p, &self.odin[1], &mut self.points, "puan");
            // Puan seçince imleç yazıya döner, Enter yine ekler.
            self.focus_input |= r.drag_stopped() || r.clicked();
        }
        if add && time_ok && !self.title.trim().is_empty() {
            let (title, time, points) = (self.title.clone(), data::parse_time(&self.time), self.points);
            if self.change(|d| {
                let id = d.add_task(&title, day, time, now);
                d.set_points(id, points);
            }) {
                self.points = *data::POINTS.start();
                self.title.clear();
                self.time.clear();
                self.day = 0;
            }
        }
        if add {
            self.focus_input = true;
        }

        self.timer_ui(ui, k, now);

        let mut open: Vec<Task> = self.data.tasks.iter().filter(|t| t.done.is_none()).cloned().collect();
        let group = |t: &Task| if t.date < today { LATE } else { t.date.num_days_from_ce() as i64 };
        open.sort_by_key(|t| (group(t), t.order, t.date, t.time.is_none(), t.time, t.id));
        let mut done: Vec<Task> =
            self.data.tasks.iter().filter(|t| t.done.is_some_and(|d| d.date() == today)).cloned().collect();
        done.sort_by_key(|t| t.order);
        self.rows.clear();
        ScrollArea::vertical().id_salt("gorevler").auto_shrink(false).show(ui, |ui| {
            if open.is_empty() && done.is_empty() {
                ui.add_space(8.0 * p);
                ui.label(tr("Ufuk sakin, bekleyen iş yok.", "The horizon is calm. Nothing is waiting."));
                ui.add(Label::new(k.dim(tr("Yukarı yaz. Saat verirsen vaktinde haber veririm.", "Write above. Add a time and I will tell you when it comes."))).wrap());
            }
            let mut last = None;
            for t in &open {
                let name = if t.date < today { tr("Gecikenler", "Overdue").to_string() } else { data::relative_day(t.date, today) };
                if last.as_ref() != Some(&name) {
                    k.section(ui, &name, if t.date < today { WARN } else { k.s.accent });
                    last = Some(name);
                }
                self.task_row(ui, k, group(t), t, now);
            }
            if !done.is_empty() {
                k.section(ui, tr("Bugün bitenler", "Done today"), k.s.dim);
                for t in &done {
                    self.task_row(ui, k, DONE, t, now);
                }
            }
            self.settle(ui, k);
        });
    }

    /// Sürüklenebilir kutu. Tutulan kutu imleçle gezer, eski yerinde boşluğu kalır.
    fn drag_row(&mut self, ui: &mut Ui, k: Kit, lit: bool, list: i64, id: u64, add: impl FnOnce(&mut Self, &mut Ui)) {
        let p = self.p;
        let key = Id::new(("tutamak", id));
        let held = self.drag.as_ref().is_some_and(|d| (d.list, d.id) == (list, id));
        let rect = if held {
            let layer = LayerId::new(Order::Tooltip, key);
            let view = ui.clip_rect();
            let b = UiBuilder::new().layer_id(layer);
            let (r, _) = ui
                .scope_builder(b, |ui| {
                    ui.set_clip_rect(Rect::EVERYTHING);
                    k.row(ui, lit, key, true, |ui| add(self, ui))
                })
                .inner;
            ui.painter().add(slab(r, [k.s.field, BLACK, k.s.slab[2]], k.s.slab[2], p));
            if let (Some(at), Some(d)) = (ui.ctx().pointer_interact_pos(), &mut self.drag) {
                let top = (at.y - d.grab).min(view.bottom() - r.height()).max(view.top());
                let dy = ((top - r.top()) / p).round() * p;
                d.ghost = r.translate(vec2(0.0, dy));
                ui.ctx().transform_layer_shapes(layer, emath::TSTransform::from_translation(vec2(0.0, dy)));
            }
            r
        } else {
            let (r, grip) = k.row(ui, lit, key, false, |ui| add(self, ui));
            if grip.drag_started() {
                let y = ui.input(|i| i.pointer.press_origin()).map_or(r.center().y, |o| o.y);
                self.drag = Some(Drag { list, id, grab: y - r.top(), ghost: r });
            }
            r
        };
        self.rows.push((list, id, rect));
    }

    /// Liste çizildikten sonra: bırakılacak yeri gösterir, bırakılınca sırayı kaydeder.
    fn settle(&mut self, ui: &mut Ui, k: Kit) {
        let p = self.p;
        let Some(d) = &self.drag else { return };
        if (d.list == NOTES) != (k.i == 1) {
            return;
        }
        let rows: Vec<(u64, Rect)> = self.rows.iter().filter(|r| r.0 == d.list).map(|r| (r.1, r.2)).collect();
        let Some(from) = rows.iter().position(|r| r.0 == d.id) else {
            // Kutu bu sırada silindi ya da tamamlandı.
            self.drag = None;
            return;
        };
        let (list, id, ghost) = (d.list, d.id, d.ghost);
        let others: Vec<(u64, Rect)> = rows.iter().filter(|r| r.0 != id).copied().collect();
        // Yön önemli: kutunun ön kenarı komşunun ortasını geçince yer değişir.
        let to = others
            .iter()
            .enumerate()
            .filter(|(n, (_, r))| if *n < from { ghost.top() > r.center().y } else { ghost.bottom() > r.center().y })
            .count();
        if to != from {
            let gap = ui.spacing().item_spacing.y / 2.0;
            let y = if to == 0 { others[0].1.top() - gap } else { others[to - 1].1.bottom() + gap };
            let y = (y / p).round() * p;
            let line = Rect::from_min_max(pos2(ghost.left(), y - p), pos2(ghost.right(), y + p));
            ui.painter().add(fill(line, k.s.accent));
            for x in [line.left(), line.right() - 4.0 * p] {
                ui.painter().add(fill(Rect::from_min_size(pos2(x, y - 2.0 * p), Vec2::splat(4.0 * p)), k.s.accent_hi));
            }
        }
        let (down, esc, at) = ui.input(|i| (i.pointer.primary_down(), i.key_pressed(Key::Escape), i.pointer.interact_pos()));
        if esc || !down {
            self.drag = None;
            if !esc && to != from {
                let mut ids: Vec<u64> = others.iter().map(|r| r.0).collect();
                ids.insert(to, id);
                self.change(|d| if list == NOTES { d.sort_notes(&ids) } else { d.sort_tasks(&ids) });
            }
            return;
        }
        // Kenara yaklaşınca liste kayar.
        if let Some(at) = at {
            let (view, edge) = (ui.clip_rect(), 16.0 * p);
            let push = (view.top() + edge - at.y).max(0.0) - (at.y - view.bottom() + edge).max(0.0);
            if push != 0.0 {
                ui.scroll_with_delta(vec2(0.0, push.clamp(-edge, edge) * 0.4));
                ui.ctx().request_repaint();
            }
        }
    }

    fn task_row(&mut self, ui: &mut Ui, k: Kit, list: i64, t: &Task, now: NaiveDateTime) {
        let done = t.done.is_some();
        let today = now.date();
        let days = if done { 0 } else { (today - t.first_date).num_days() };
        // Küçük pencerede saat, gecikme ve eylemler tek satıra sığmaz.
        let tight = self.view != View::Main && !done && days > 0 && t.due().is_some();
        let links = |me: &mut Self, ui: &mut Ui| {
            ui.spacing_mut().item_spacing.x = 5.0 * k.p;
            if k.link(ui, tr("Sil", "Delete")).clicked() {
                let id = t.id;
                if me.change(|d| d.tasks.retain(|x| x.id != id)) {
                    me.undo = Some((Undo::Task(t.clone()), Instant::now()));
                }
            }
            if k.link(ui, tr("Düzenle", "Edit")).clicked() {
                me.start_edit(Edit::task(t), now);
            }
            if !done {
                let (label, to) =
                    if t.date < today { (tr("Bugüne al", "To today"), today) } else { (tr("Ertesi güne", "Next day"), t.date + Duration::days(1)) };
                if k.link(ui, label).clicked() {
                    me.change(|d| {
                        d.settle(now);
                        d.move_to(t.id, to);
                    });
                }
            }
        };
        self.drag_row(ui, k, !done, list, t.id, |me, ui| {
            if me.edit_form(ui, k, t.id, !done, now) {
                return;
            }
            ui.horizontal_top(|ui| {
                if k.check(ui, done, &t.title) {
                    me.change(|d| d.set_done(t.id, !done, now));
                }
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    let mut s = RichText::new(&t.title).color(k.s.ink);
                    if done {
                        s = s.color(k.s.ink_dim).strikethrough();
                    }
                    ui.add(Label::new(s).wrap());
                    ui.horizontal(|ui| {
                        if !t.missed {
                            let (r, _) = ui.allocate_exact_size(vec2(7.0, 11.0) * k.p, Sense::hover());
                            ui.painter().add(bitmap(r.min + vec2(0.0, 2.0) * k.p, &ICON_POINT, if done { GOLD[2] } else { GOLD[0] }, k.p));
                            let n = t.earned.unwrap_or(t.points as i64);
                            if t.earned.is_some() || !done {
                                ui.label(RichText::new(if done { format!("+{n}") } else { n.to_string() }).color(GOLD[0]));
                            }
                        }
                        if !done {
                            if let Some(d) = t.due() {
                                let c = if d < now { WARN } else { k.s.accent };
                                let (r, _) = ui.allocate_exact_size(vec2(5.0, 11.0) * k.p, Sense::hover());
                                ui.painter().add(bitmap(r.min + vec2(0.0, 2.0) * k.p, &ICON_CLOCK, c, k.p));
                                ui.label(RichText::new(data::clock(d.time())).color(c));
                            }
                            if days > 0 {
                                ui.label(k.dim(if en() { format!("{days} day{} late", if days == 1 { "" } else { "s" }) } else { format!("{days} gündür") }));
                            }
                        }
                        if !tight {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| links(me, ui));
                        }
                    });
                    if tight {
                        ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| links(me, ui)));
                    }
                });
            });
        });
    }

    /// Zamanlayıcı: kapalıyken süre seçimi, çalışırken geri sayım.
    fn timer_ui(&mut self, ui: &mut Ui, k: Kit, now: NaiveDateTime) {
        if let Some(t) = self.data.timer.clone() {
            let s = t.left(now);
            let clock = if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) };
            let (name, c) = match (t.paused.is_some(), t.resting) {
                (true, _) => (tr("Ara verildi", "Paused"), k.s.dim),
                (_, true) => (tr("Mola", "Break"), k.s.accent),
                _ => (tr("Çalışma", "Work"), GOLD[0]),
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(name).color(c));
                ui.label(RichText::new(clock).color(k.s.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if k.button(ui, tr("Bitir", "End"), false, true).on_hover_text(tr("Döngüyü bitirir.", "Ends the cycle.")).clicked() {
                        self.change(|d| d.timer = None);
                        self.timer = false;
                    }
                    let go = t.paused.is_some();
                    if k.button(ui, if go { tr("Devam et", "Resume") } else { tr("Ara ver", "Pause") }, go, true).clicked() {
                        self.change(|d| d.toggle_timer(now));
                    }
                });
            });
            return;
        }
        if !self.timer {
            return;
        }
        let (mut work, mut rest) = self.data.timer_last.unwrap_or((60, 10));
        let was = (work, rest);
        let name = |m: i64| match m {
            0 => tr("Yok", "None").to_string(),
            90 => tr("1.30", "1:30").into(),
            m if m % 60 == 0 => format!("{} {}", m / 60, tr("sa", "h")),
            m => m.to_string(),
        };
        for (label, list, v) in [(tr("Çalışma", "Work"), data::WORKS, &mut work), (tr("Mola", "Break"), data::RESTS, &mut rest)] {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(38.0, 17.0) * self.p, Sense::hover());
                let g = ui.painter().layout_no_wrap(label.into(), FontId::proportional(11.0 * self.p), k.s.dim);
                ui.painter().galley(r.min + vec2(0.0, 3.0 * self.p), g, k.s.dim);
                for m in list {
                    let tip = if m == 0 { tr("Mola yok, tek çalışma", "No break, work once").into() } else { data::span(m) };
                    if k.button(ui, &name(m), *v == m, true).on_hover_text(tip).clicked() {
                        *v = m;
                    }
                }
            });
        }
        if (work, rest) != was {
            self.change(|d| d.timer_last = Some((work, rest)));
        }
        ui.horizontal(|ui| {
            ui.label(k.dim(if rest > 0 { tr("Sen bitirene dek döner.", "Repeats until you end it.") } else { tr("Süre dolunca biter.", "Ends when time is up.") }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if k.button(ui, tr("Başlat", "Start"), true, true).clicked() {
                    self.change(|d| d.start_timer(work, rest, now));
                }
            });
        });
    }
    fn timer_button(&mut self, ui: &mut Ui, k: Kit) {
        if self.data.timer.is_none() && k.button(ui, tr("Zamanlayıcı", "Timer"), self.timer, true).on_hover_text(tr("Çalışma ve mola süresi", "Work and break times")).clicked() {
            self.timer = !self.timer;
            self.settings = false;
        }
    }

    fn focus_button(&mut self, ui: &mut Ui, k: Kit, now: NaiveDateTime) {
        // İkisi birden çalışmaz: odakta kuşlar gider, zamanlayıcıda haber getirirler.
        if self.data.timer.is_some() {
            return;
        }
        if self.data.focus_active(now) {
            let left = (self.data.focus_until.unwrap() - now).num_seconds() / 60 + 1;
            if k.button(ui, &if en() { format!("{left} min left, end focus") } else { format!("Odak: {left} dk kaldı, bitir") }, true, true).clicked() {
                self.change(|d| d.focus_until = None);
            }
        } else if k.button(ui, tr("25 dk odaklan", "Focus 25 min"), false, true).on_hover_text(tr("Kuzgunlar uçup gider, süre dolunca döner.", "The ravens fly away and return when time is up.")).clicked() {
            self.change(|d| d.focus_until = Some(now + Duration::minutes(data::FOCUS_MIN)));
        }
    }

    // ---- Muninn ----

    fn muninn(&mut self, ui: &mut Ui, now: NaiveDateTime) {
        let k = Kit::new(1, self.p);
        let p = self.p;
        let today = now.date();
        let w = ui.available_width();
        let r = k.field(ui, &mut self.note, tr("Neyi aklımda tutayım?", "What should I remember?"), w, 2, k.s.text);
        if self.view == View::Muninn && std::mem::take(&mut self.focus_input) {
            r.request_focus();
        }
        let mut add = r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && !i.modifiers.shift);
        ui.horizontal(|ui| {
            k.field(ui, &mut self.search, tr("Hafızada ara", "Search memory"), 120.0 * p, 1, k.s.text);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| add |= k.button(ui, tr("Sakla", "Keep"), true, true).clicked());
        });
        if add && !self.note.trim().is_empty() {
            let text = self.note.clone();
            if self.change(|d| d.add_note(&text, now)) {
                self.note.clear();
            }
        }

        let q = fold(self.search.trim());
        // Düzenlenen not aramaya uymasa da ekranda kalır.
        let editing = self.edit.as_ref().map(|e| e.id);
        let notes: Vec<Note> =
            self.data.notes.iter().rev().filter(|n| editing == Some(n.id) || fold(&n.text).contains(&q)).cloned().collect();
        let mut done: Vec<(NaiveDateTime, String)> = self
            .data
            .tasks
            .iter()
            .filter_map(|t| Some((t.done?, t.title.clone())))
            .filter(|(d, t)| fold(t).contains(&q) && (!q.is_empty() || d.date() >= today - Duration::days(14)))
            .collect();
        done.sort_by(|a, b| b.0.cmp(&a.0));
        let yesterday = today - Duration::days(1);
        let summary = q.is_empty().then(|| self.yesterday(yesterday)).flatten();
        self.rows.clear();
        ScrollArea::vertical().id_salt("hafiza").auto_shrink(false).show(ui, |ui| {
            if let Some(s) = summary {
                k.section(ui, tr("Dün", "Yesterday"), k.s.accent);
                ui.add(Label::new(s).wrap());
            }
            if notes.is_empty() && done.is_empty() {
                ui.add_space(8.0 * p);
                if q.is_empty() {
                    ui.label(tr("Raflar henüz boş.", "The shelves are still empty."));
                    ui.add(Label::new(k.dim(tr("Not yaz ya da Huginn'deki işleri bitir. Hepsini saklarım.", "Write a note or finish tasks with Huginn. I keep them all."))).wrap());
                } else {
                    ui.label(tr("Böyle bir şey hatırlamıyorum.", "I do not remember anything like that."));
                }
            }
            if !notes.is_empty() {
                k.section(ui, tr("Notlar", "Notes"), k.s.accent);
            }
            for n in &notes {
                self.drag_row(ui, k, true, NOTES, n.id, |me, ui| {
                    if me.edit_form(ui, k, n.id, false, now) {
                        return;
                    }
                    ui.add(Label::new(RichText::new(&n.text).color(k.s.ink)).wrap().selectable(true));
                    ui.horizontal(|ui| {
                        let when = format!("{}, {}", data::relative_day(n.created.date(), today), data::clock(n.created.time()));
                        ui.label(RichText::new(when).color(k.s.ink_dim));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 5.0 * k.p;
                            if k.link(ui, tr("Sil", "Delete")).clicked() {
                                let id = n.id;
                                let at = me.data.notes.iter().position(|x| x.id == id).unwrap_or(0);
                                if me.change(|d| d.notes.retain(|x| x.id != id)) {
                                    me.undo = Some((Undo::Note(n.clone(), at), Instant::now()));
                                }
                            }
                            if k.link(ui, tr("Düzenle", "Edit")).clicked() {
                                me.start_edit(Edit::note(n), now);
                            }
                        });
                    });
                });
            }
            self.settle(ui, k);
            let mut last: Option<NaiveDate> = None;
            for (d, t) in &done {
                if last != Some(d.date()) {
                    k.section(ui, &{
                        let day = data::relative_day(d.date(), today);
                        if en() { format!("Done: {day}") } else { format!("{day} bitenler") }
                    }, k.s.dim);
                    last = Some(d.date());
                }
                ui.horizontal(|ui| {
                    ui.label(k.dim(data::clock(d.time())));
                    ui.add(Label::new(t).wrap());
                });
            }
        });
    }

    fn yesterday(&self, y: NaiveDate) -> Option<String> {
        let done = self.data.tasks.iter().filter(|t| t.done.is_some_and(|d| d.date() == y)).count();
        let left: Vec<&str> =
            self.data.tasks.iter().filter(|t| t.done.is_none() && t.date <= y).map(|t| t.title.as_str()).collect();
        if en() {
            let left_text = match left.len() {
                0 => String::new(),
                1..=3 => format!("Still open: {}.", left.join(", ")),
                n => format!("Still open: {} and {} more.", left[..3].join(", "), n - 3),
            };
            return match (done, left.is_empty()) {
                (0, true) => None,
                (0, false) => Some(left_text),
                (n, _) => Some(format!("You finished {n} task{}. {left_text}", if n == 1 { "" } else { "s" }).trim_end().into()),
            };
        }
        let left_text = match left.len() {
            0 => String::new(),
            1..=3 => format!("Kalanlar: {}.", left.join(", ")),
            n => format!("Kalanlar: {} ve {} iş daha.", left[..3].join(", "), n - 3),
        };
        match (done, left.is_empty()) {
            (0, true) => None,
            (0, false) => Some(left_text),
            (n, _) => Some(format!("{n} iş bitirdin. {left_text}").trim_end().into()),
        }
    }

    // ---- ayarlar ve çerçeve ----

    fn settings(&mut self, ui: &mut Ui) {
        let k = Kit::new(0, self.p);
        let p = self.p;
        let before = self.data.settings.clone();
        let mut s = before.clone();
        let mut auto = self.autostart;
        let mut held = false;
        k.section(ui, tr("Ayarlar", "Settings"), k.s.accent);
        ui.add_space(4.0 * p);
        Grid::new("ayarlar").num_columns(2).spacing(vec2(16.0, 9.0) * p).show(ui, |ui| {
            let name = |ui: &mut Ui, t: &str| {
                ui.horizontal(|ui| {
                    ui.set_min_height(17.0 * p);
                    ui.label(t);
                });
            };
            name(ui, tr("Kuzgun sesi", "Raven sound"));
            ui.horizontal(|ui| {
                if k.check(ui, s.sound, tr("Kuzgun sesi", "Raven sound")) {
                    s.sound = !s.sound;
                }
                // On basamaklı ses sütunları
                let (r, resp) = ui.allocate_exact_size(vec2(70.0, 17.0) * p, if s.sound { Sense::click_and_drag() } else { Sense::hover() });
                held = resp.dragged();
                if let Some(pos) = resp.interact_pointer_pos() {
                    s.volume = (((pos.x - r.left()) / (7.0 * p)).floor() + 1.0).clamp(1.0, 10.0) / 10.0;
                }
                for n in 0..10 {
                    let on = s.sound && (n as f32) < (s.volume * 10.0).round();
                    let h = 4.0 + n as f32 * 1.4;
                    let bar = Rect::from_min_max(pos2(r.left() + n as f32 * 7.0 * p, r.bottom() - h.round() * p), pos2(r.left() + (n as f32 * 7.0 + 5.0) * p, r.bottom()));
                    ui.painter().add(fill(bar, if on { k.s.accent } else { k.s.slab[1] }));
                }
                for (i, n) in [tr("Huginn'i dinle", "Hear Huginn"), tr("Muninn'i dinle", "Hear Muninn")].iter().enumerate() {
                    if k.button(ui, n, false, s.sound).clicked() {
                        win::tell_core(win::MSG_CAW, i);
                    }
                }
            });
            ui.end_row();
            name(ui, tr("Dil / Language", "Language / Dil"));
            ui.horizontal(|ui| {
                for (i, n) in ["Türkçe", "English"].iter().enumerate() {
                    if k.button(ui, n, s.lang == i as u8, true).clicked() {
                        s.lang = i as u8;
                    }
                }
            });
            ui.end_row();
            for (label, v, names) in [
                (tr("Kuş boyu", "Bird size"), &mut s.size, [tr("Küçük", "Small"), tr("Orta", "Medium"), tr("Büyük", "Large")]),
                (tr("Uçuş sıklığı", "Flights"), &mut s.flights, [tr("Az", "Few"), tr("Normal", "Normal"), tr("Çok", "Many")]),
            ] {
                name(ui, label);
                ui.horizontal(|ui| {
                    for (i, n) in names.iter().enumerate() {
                        if k.button(ui, n, *v == i as u8, true).clicked() {
                            *v = i as u8;
                        }
                    }
                });
                ui.end_row();
            }
            name(ui, tr("Açılış", "Startup"));
            ui.horizontal(|ui| {
                ui.set_min_height(17.0 * p);
                let t = tr("Bilgisayar açılınca kuzgunlar da gelsin", "Bring the ravens when the computer starts");
                let hit = k.check(ui, auto, t);
                if hit || ui.add(Label::new(RichText::new(t).color(k.s.text)).sense(Sense::click())).clicked() {
                    auto = !auto;
                }
            });
            ui.end_row();
        });
        if auto != self.autostart && win::set_autostart(auto) {
            self.autostart = auto;
        }
        if s != before {
            self.data.settings = s.clone();
        }
        // Ses sütunları sürüklenirken dosyaya yazma, bırakılınca yaz.
        if !held {
            let saved = data::load().map(|d| d.settings).unwrap_or(before);
            if s != saved {
                self.change(|d| d.settings = s);
            }
        }
    }

    /// Silme sonrası geri alma ya da hata; gösterecek şey varsa true.
    fn undo_bar(&mut self, ui: &mut Ui, k: Kit) -> bool {
        if self.undo.as_ref().is_some_and(|u| u.1.elapsed().as_secs() >= 8) {
            self.undo = None;
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(WARN));
            return true;
        }
        if self.undo.is_none() {
            return false;
        }
        ui.label(tr("Silindi.", "Deleted."));
        if k.button(ui, tr("Geri al", "Undo"), true, true).clicked() {
            match self.undo.take().unwrap().0 {
                Undo::Task(t) => self.change(|d| d.tasks.push(t)),
                Undo::Note(n, at) => self.change(|d| d.notes.insert(at.min(d.notes.len()), n)),
            };
        }
        true
    }

    /// Kuşun duvarı, sahnesi ve asılı tabelası. Sahnenin altında kalan alanı döner.
    fn world(&self, ui: &Ui, i: usize, r: Rect, lines: &[String]) -> Rect {
        let (p, k) = (self.p, Kit::new(i, self.p));
        let paint = ui.painter();
        let uv = Rect::from_min_size(Pos2::ZERO, r.size() / (48.0 * p));
        paint.image(self.walls[i].id(), r, uv.into(), Color32::WHITE);
        let [w, h4] = self.scenes[i].size();
        let size = vec2(w as f32, h4 as f32 / 4.0) * p;
        let f = (ui.input(|i| i.time) * 3.0) as usize % 4;
        let at = Rect::from_min_size(r.min, size);
        paint.image(self.scenes[i].id(), at, Rect::from_min_max(pos2(0.0, f as f32 / 4.0), pos2(1.0, (f + 1) as f32 / 4.0)), Color32::WHITE);
        // Sahnenin altındaki gölge
        for (n, a) in [150u8, 90, 40].into_iter().enumerate() {
            paint.add(fill(Rect::from_min_size(at.left_bottom() + vec2(0.0, n as f32 * p), vec2(r.width(), p)), Color32::from_black_alpha(a)));
        }
        // Tabela: Huginn'de zincirle asılı taş, Muninn'de iple asılı parşömen
        let font = |s: f32| FontId::proportional(11.0 * s * p);
        let (ink, soft) = if i == 0 { (k.s.accent, k.s.text) } else { (hex(0x5b2f9e), k.s.ink) };
        let name = paint.layout_no_wrap(TITLES[i].into(), font(2.0), ink);
        let rows: Vec<_> = lines.iter().map(|l| paint.layout_no_wrap(l.clone(), font(1.0), soft)).collect();
        let tw = rows.iter().map(|g| g.size().x).fold(name.size().x, f32::max);
        // Ana pencerede ortayı Odin'in tablosu kaplar.
        let x = if self.view == View::Main && i == 1 { 81.0 } else { 8.0 };
        let plate = Rect::from_min_size(r.min + vec2(x, 10.0) * p, vec2((tw / p).ceil() + 14.0 + 2.0 * i as f32, 29.0 + 4.0 * i as f32 + 12.0 * lines.len() as f32) * p);
        for x in [plate.left() + 9.0 * p, plate.right() - 10.0 * p] {
            for n in 0..12 {
                let c = if i == 0 { [hex(0x7f9aa3), hex(0x34505c)][n % 2] } else { [hex(0xc9a25a), hex(0x8a6a3a)][n / 2 % 2] };
                paint.add(fill(Rect::from_min_size(pos2(x, r.top() + n as f32 * p), Vec2::splat(p)), c));
            }
        }
        paint.add(if i == 0 { slab(plate, k.s.slab, BLACK, p) } else { scroll(plate, p) });
        let mut y = plate.top() + (4.0 + 2.0 * i as f32) * p;
        if i == 0 {
            paint.galley(pos2(plate.left() + 8.0 * p, y + p), name.clone(), BLACK);
        }
        paint.galley(pos2(plate.left() + 7.0 * p, y), name, ink);
        y += 21.0 * p;
        for g in rows {
            paint.galley(pos2(plate.left() + 7.0 * p, y), g, soft);
            y += 12.0 * p;
        }
        Rect::from_min_max(pos2(r.left(), at.bottom()), r.max)
    }

    /// Pencerenin kendi kapat/küçült düğmesi.
    fn chrome_button(&self, ui: &mut Ui, right: Pos2, icon: &[&str], name: &str) -> bool {
        let p = self.p;
        let r = Rect::from_min_size(right - vec2(13.0 * p, 0.0), Vec2::splat(13.0 * p));
        let resp = ui.interact(r, Id::new(name), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, name));
        let hot = resp.hovered() || resp.has_focus();
        ui.painter().add(slab(r, [hex(0x161c26), hex(0x3a4557), BLACK], BLACK, p));
        ui.painter().add(bitmap(r.min + vec2(3.0, 3.0) * p, icon, if hot { WARN } else { hex(0xc9d2dc) }, p));
        resp.on_hover_text(name).clicked()
    }

    fn main_view(&mut self, ctx: &Context, now: NaiveDateTime) {
        let p = self.p;
        CentralPanel::default().frame(Frame::new()).show(ctx, |ui| {
            let outer = ui.max_rect();
            let all = outer.shrink(AURA * p);
            self.draw_aura(ui, outer);
            ui.painter().add(fill(all, BLACK));
            let bar = Rect::from_min_size(all.min, vec2(all.width(), 17.0 * p));
            let foot = Rect::from_min_max(pos2(all.left(), all.bottom() - 27.0 * p), all.max);
            let body = Rect::from_min_max(bar.left_bottom(), foot.right_top());

            // Başlık şeridi
            if ui.interact(bar, Id::new("tasi"), Sense::drag()).drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.painter().with_clip_rect(all).add(slab(bar.expand2(vec2(p, 0.0)), [hex(0x10151d), hex(0x2b3442), BLACK], BLACK, p));
            let g = ui.painter().layout_no_wrap(tr("Huginn ve Muninn", "Huginn and Muninn").into(), FontId::proportional(11.0 * p), hex(0xc9d2dc));
            let at = bar.min + vec2(9.0, 4.0) * p;
            ui.painter().galley(at, g, Color32::WHITE);
            let corner = bar.right_top() + vec2(-3.0, 2.0) * p;
            if self.chrome_button(ui, corner, &ICON_CLOSE, tr("Kapat", "Close")) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            if self.chrome_button(ui, corner - vec2(15.0 * p, 0.0), &ICON_MIN, tr("Küçült", "Minimize")) {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }

            // Kart açıkken arkadaki arayüz tıklanamaz.
            let covered = self.card != Card::None;
            // İki dünya
            let half = (body.width() / p / 2.0 + 0.1).floor() * p;
            let n = self.data.tasks.iter().filter(|t| t.done.is_none() && t.date <= now.date()).count();
            let info = [
                vec![data::day_name(now.date()), if n == 0 { tr("Bekleyen iş yok", "Nothing waiting").into() } else { if en() { format!("{n} task{} waiting", if n == 1 { "" } else { "s" }) } else { format!("{n} iş bekliyor") } }],
                vec![tr("Hafıza", "Memory").into(), match self.data.notes.len() {
                    n if !en() => format!("{n} not"),
                    1 => "1 note".into(),
                    n => format!("{n} notes"),
                }],
            ];
            let mut unders = vec![];
            for (i, lines) in info.iter().enumerate() {
                let r = Rect::from_min_size(body.min + vec2(half * i as f32, 0.0), vec2(half, body.height()));
                unders.push(self.world(ui, i, r, lines));
            }
            for (i, mut inner) in unders.into_iter().enumerate() {
                if self.settings {
                    if i == 1 {
                        continue;
                    }
                    // Ayarlar iki yarının altını birden kaplar.
                    inner.max.x = body.right();
                    let uv = Rect::from_min_size(Pos2::ZERO, inner.size() / (48.0 * p));
                    let id = self.walls[0].id();
                    let r = Rect::from_min_max(inner.min + vec2(0.0, 3.0 * p), inner.max);
                    ui.painter().image(id, r, uv, Color32::WHITE);
                }
                let area = Rect::from_min_max(inner.min + vec2(10.0, 9.0) * p, inner.max - vec2(10.0, 0.0) * p);
                ui.scope_builder(UiBuilder::new().max_rect(area).id_salt(("yari", i)), |ui| {
                    ui.set_clip_rect(area.expand(2.0 * p));
                    if covered {
                        ui.disable();
                    }
                    Kit::new(i, p).apply(ui);
                    match (self.settings, i) {
                        (true, _) => self.settings(ui),
                        (_, 0) => self.huginn(ui, now),
                        _ => self.muninn(ui, now),
                    }
                });
            }
            if self.settings {
                let r = Rect::from_min_size(body.min + vec2(half, 0.0), vec2(half, self.scenes[1].size()[1] as f32 / 4.0 * p));
                self.pillar(ui, Rect::from_min_max(pos2(r.left(), body.top()), pos2(r.left(), r.bottom())));
            } else {
                self.pillar(ui, Rect::from_min_max(pos2(body.left() + half, body.top()), pos2(body.left() + half, body.bottom())));
            }

            // Alt şerit
            ui.painter().with_clip_rect(all).add(slab(foot.expand2(vec2(p, 0.0)), [hex(0x10151d), hex(0x2b3442), BLACK], BLACK, p));
            let area = foot.shrink2(vec2(10.0, 5.0) * p);
            ui.scope_builder(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)), |ui| {
                let k = Kit::new(0, p);
                if covered {
                    ui.disable();
                }
                k.apply(ui);
                if k.button(ui, "i", true, true).on_hover_text(tr("Kuzgunlar kimdir?", "Who are the ravens?")).clicked() {
                    (self.card, self.card_at) = (Card::Info, None);
                }
                if !self.undo_bar(ui, k) {
                    ui.label(k.dim(tr("Kapatınca kuzgunlar arkada çalışır.", "The ravens stay when you close this.")));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if k.button(ui, tr("Kuzgunları kapat", "Quit"), false, true).on_hover_text(tr("Uygulamayı tamamen kapatır, hatırlatma da gelmez.", "Closes the app completely. No reminders will come.")).clicked() {
                        win::tell_core(win::MSG_QUIT, 0);
                        ctx.send_viewport_cmd(ViewportCommand::Close);
                    }
                    if k.button(ui, if self.settings { tr("Geri dön", "Back") } else { tr("Ayarlar", "Settings") }, false, true).clicked() {
                        self.settings = !self.settings;
                    }
                    self.focus_button(ui, k, now);
                    self.timer_button(ui, k);
                });
            });
            if covered {
                self.odin_board(ui, pos2(body.left() + half, body.top()));
                self.card_view(ui, Rect::from_min_max(bar.left_bottom(), all.max));
            }
            // Çerçevenin kendisi de iki renkte parlar.
            let paint = ui.painter();
            for (i, s) in [&STONE, &ARCHIVE].into_iter().enumerate() {
                let r = Rect::from_min_size(all.min + vec2(half * i as f32, 0.0), vec2(half, all.height()));
                let side = |d: f32| if i == 0 { r.left() + d * p } else { r.right() - (d + 1.0) * p };
                for (d, c) in [s.accent_hi, s.accent, s.accent_lo.gamma_multiply(0.7), s.accent_lo.gamma_multiply(0.3)].into_iter().enumerate() {
                    let d = d as f32;
                    paint.add(fill(Rect::from_min_size(pos2(r.left(), r.top() + d * p), vec2(r.width(), p)), c));
                    paint.add(fill(Rect::from_min_size(pos2(r.left(), r.bottom() - (d + 1.0) * p), vec2(r.width(), p)), c));
                    paint.add(fill(Rect::from_min_size(pos2(side(d), r.top()), vec2(p, r.height())), c));
                }
            }
            if !covered {
                self.odin_board(ui, pos2(body.left() + half, body.top()));
            }
        });
    }

    /// İki kuşun arasında, omuzlarında kuzgunlarla Odin ve puanı. Tepesi çerçeveden taşar.
    fn odin_board(&self, ui: &mut Ui, top: Pos2) {
        let p = self.p;
        let [w, h] = self.odin[0].size();
        let size = vec2(w as f32, h as f32) * p;
        let scene = self.scenes[0].size()[1] as f32 / 4.0;
        let r = Rect::from_min_size(pos2(top.x - size.x / 2.0, top.y + (scene + 2.0) * p - size.y), size);
        let paint = ui.painter();
        paint.image(self.odin[0].id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        let text = |s: String, k: f32, c| paint.layout_no_wrap(s, FontId::proportional(11.0 * k * p), c);
        let snap = |x: f32| r.left() + ((x - r.left()) / p).round() * p;
        // Tablonun üstündeki ad levhası
        let g = text(tr("ODİN PUANI", "ODIN POINTS").into(), 1.0, GOLD[0]);
        let wide = ((g.size().x / p / 2.0).ceil() * 2.0 + 14.0) * p;
        let plate = Rect::from_min_size(pos2(r.center().x - wide / 2.0, r.bottom() - 40.0 * p), vec2(wide, 15.0 * p));
        paint.add(slab(plate, [GOLD[3], GOLD[0], GOLD[2]], BLACK, p));
        paint.galley(pos2(snap(r.center().x - g.size().x / 2.0), plate.top() + 2.0 * p), g, GOLD[0]);
        let s = format!("{:05}", self.data.score);
        let (g, back) = (text(s.clone(), 2.0, GOLD[0]), text(s, 2.0, BLACK));
        let at = pos2(snap(r.center().x - g.size().x / 2.0), r.bottom() - 25.0 * p);
        paint.galley(at + vec2(p, p), back, BLACK);
        paint.galley(at, g, GOLD[0]);
        let board = Rect::from_min_max(pos2(r.left() + 10.0 * p, plate.top()), r.max - vec2(10.0 * p, 0.0));
        ui.interact(board, Id::new("odin"), Sense::hover()).on_hover_text(tr(
            "Gününde biten iş seçtiğin kadar puan kazandırır. Günü geçen iş 10 puan götürür.",
            "A task done on its day earns the points you chose. A task that misses its day costs 10 points.",
        ));
    }

    /// Öndeyken yavaşça dalgalanan ışık; arkadayken durur, işlemciyi yormaz.
    fn draw_aura(&mut self, ui: &Ui, r: Rect) {
        let live = ui.input(|i| i.focused);
        if live || self.aura.is_none() {
            self.aura_t += ui.input(|i| i.stable_dt).min(0.2);
            let img = aura((r.width() / self.p).round() as usize, (r.height() / self.p).round() as usize, self.aura_t);
            match &mut self.aura {
                Some(t) => t.set(img, TextureOptions::NEAREST),
                None => self.aura = Some(ui.ctx().load_texture("isik", img, TextureOptions::NEAREST)),
            }
        }
        if let Some(t) = &self.aura {
            ui.painter().image(t.id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        }
    }

    /// Hikâye parşömeni ya da bilgi kartı.
    fn card_view(&mut self, ui: &mut Ui, room: Rect) {
        let p = self.p;
        let now = ui.input(|i| i.time);
        let t = ((now - *self.card_at.get_or_insert(now)) / 0.9).min(1.0) as f32;
        let open = 1.0 - (1.0 - t).powi(3);
        if t < 1.0 {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        }
        ui.painter().add(fill(room, Color32::from_black_alpha((170.0 * open) as u8)));
        let snap = |v: f32| (v / p).round() * p;
        let mut next = None;
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            next = Some(Card::None);
        }
        let face = |ui: &Ui, i: usize, at: Pos2| {
            let [w, h] = self.faces[i].size();
            let r = Rect::from_min_size(at, vec2(w as f32, h as f32) * p);
            ui.painter().image(self.faces[i].id(), r, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
        };
        let line = 14.0 * p;
        if self.card == Card::Story {
            let full = vec2(392.0 * p, (298.0 * p).min(room.height() - 12.0 * p));
            let size = vec2(full.x, snap(24.0 * p + (full.y - 24.0 * p) * open));
            let min = room.center() - size / 2.0;
            let r = Rect::from_min_size(pos2(snap(min.x), snap(min.y)), size);
            ui.painter().add(grand_scroll(r, p));
            let page = Rect::from_min_size(pos2(r.left() + 22.0 * p, r.center().y - full.y / 2.0 + 15.0 * p), vec2(full.x - 44.0 * p, full.y - 30.0 * p));
            let page = page.translate(vec2(0.0, snap(page.top()) - page.top()));
            ui.scope_builder(UiBuilder::new().max_rect(page).id_salt("hikaye"), |ui| {
                ui.set_clip_rect(r.shrink2(vec2(8.0, 12.0) * p));
                let k = Kit::new(1, p);
                k.apply(ui);
                face(ui, 0, page.min);
                face(ui, 1, pos2(page.right() - self.faces[1].size()[0] as f32 * p, page.top()));
                let mid = |ui: &Ui, y: f32, s: f32, t: &str, c: Color32| {
                    let g = ui.painter().layout_no_wrap(t.into(), FontId::proportional(11.0 * s * p), c);
                    ui.painter().galley(pos2(snap(page.center().x - g.size().x / 2.0), page.top() + y * p), g, c);
                };
                mid(ui, 8.0, 2.0, tr("İki Kuzgunun", "The Tale of"), k.s.ink);
                mid(ui, 32.0, 2.0, tr("Hikâyesi", "Two Ravens"), hex(0x5b2f9e));
                ui.add_space(65.0 * p);
                ui.spacing_mut().item_spacing.y = 6.0 * p;
                for t in STORY[en() as usize] {
                    ui.add(Label::new(RichText::new(t).color(k.s.ink).line_height(Some(line))).wrap());
                }
                let b = Rect::from_min_size(pos2(snap(page.center().x - if en() { 23.0 } else { 31.0 } * p), page.bottom() - 17.0 * p), vec2(80.0, 17.0) * p);
                ui.scope_builder(UiBuilder::new().max_rect(b), |ui| {
                    if t >= 1.0 && k.button(ui, tr("Hoş geldiniz", "Welcome"), true, true).clicked() {
                        next = Some(Card::None);
                    }
                });
            });
        } else {
            let full = vec2(222.0 * p, (252.0 * p).min(room.height() - 40.0 * p));
            let h = snap(24.0 * p + (full.y - 24.0 * p) * open);
            let top = snap(room.center().y - 12.0 * p - full.y / 2.0);
            for i in 0..2 {
                let k = Kit::new(i, p);
                let x = snap(room.center().x + if i == 0 { -full.x - 5.0 * p } else { 5.0 * p });
                let r = Rect::from_min_size(pos2(x, top), vec2(full.x, h));
                ui.painter().add(if i == 0 { slab(r, k.s.slab, k.s.accent, p) } else { scroll(r, p) });
                let page = Rect::from_min_size(r.min + vec2(12.0, 11.0) * p, full - vec2(24.0, 22.0) * p);
                ui.scope_builder(UiBuilder::new().max_rect(page).id_salt(("kart", i)), |ui| {
                    ui.set_clip_rect(r.shrink2(vec2(2.0, 7.0) * p));
                    let head = if i == 0 { k.s.accent } else { hex(0x5b2f9e) };
                    let w = self.faces[i].size()[0] as f32 * p;
                    let (fx, tx) = if i == 0 { (page.left(), page.left() + w + 10.0 * p) } else { (page.right() - w, page.left()) };
                    face(ui, i, pos2(fx, page.top()));
                    let text = |y: f32, s: f32, t: &str, c: Color32| {
                        ui.painter().text(pos2(tx, page.top() + y * p), Align2::LEFT_TOP, t, FontId::proportional(11.0 * s * p), c);
                    };
                    text(12.0, 2.0, TITLES[i], head);
                    text(36.0, 1.0, [tr("Düşünce", "Thought"), tr("Hafıza", "Memory")][i], k.s.ink_dim);
                    ui.add_space(68.0 * p);
                    ui.spacing_mut().item_spacing.y = 3.0 * p;
                    for (q, a) in ABOUT[en() as usize][i] {
                        ui.label(RichText::new(q).color(head));
                        ui.add(Label::new(RichText::new(a).color(k.s.ink).line_height(Some(line))).wrap());
                        ui.add_space(5.0 * p);
                    }
                });
            }
            let b = Rect::from_min_size(pos2(snap(room.center().x - 64.0 * p), top + full.y + 7.0 * p), vec2(160.0, 17.0) * p);
            ui.scope_builder(UiBuilder::new().max_rect(b).layout(Layout::left_to_right(Align::Center)), |ui| {
                let k = Kit::new(0, p);
                k.apply(ui);
                if t >= 1.0 {
                    if k.button(ui, tr("Hikâyeyi oku", "Read the story"), false, true).clicked() {
                        next = Some(Card::Story);
                    }
                    if k.button(ui, tr("Kapat", "Close"), true, true).clicked() {
                        next = Some(Card::None);
                    }
                }
            });
        }
        if let Some(c) = next {
            if self.card == Card::Story && !self.data.story_seen {
                self.change(|d| d.story_seen = true);
            }
            (self.card, self.card_at) = (c, None);
        }
    }

    /// İki dünyayı ayıran örgülü direk.
    fn pillar(&self, ui: &Ui, line: Rect) {
        let p = self.p;
        let r = Rect::from_min_max(pos2(line.left() - 4.0 * p, line.top()), pos2(line.left() + 4.0 * p, line.bottom()));
        let paint = ui.painter().with_clip_rect(r);
        paint.add(fill(r, BLACK));
        paint.add(fill(r.shrink2(vec2(p, 0.0)), hex(0x232a36)));
        let braid = ["##..##", ".####.", "..##..", ".####.", "##..##", "#....#"];
        let (mut y, mut n) = (r.top(), 0);
        while y < r.bottom() {
            let c = [hex(0x4f8f95), hex(0x7d63ad)][n % 2];
            paint.add(bitmap(pos2(r.left() + p, y), &braid, c, p));
            y += 6.0 * p;
            n += 1;
        }
    }

    fn small_view(&mut self, ctx: &Context, i: usize, now: NaiveDateTime) {
        let (p, k) = (self.p, Kit::new(i, self.p));
        CentralPanel::default().frame(Frame::new().fill(BLACK)).show(ctx, |ui| {
            let all = ui.max_rect();
            let r = all.shrink(2.0 * p);
            let sub = if i == 0 { data::short_day(now.date()) } else { tr("Unutmaz", "Never forgets").into() };
            let scene_h = self.scenes[i].size()[1] as f32 / 4.0 * p;
            if ui.interact(Rect::from_min_size(all.min, vec2(all.width(), scene_h)), Id::new("tasi"), Sense::drag()).drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::StartDrag);
            }
            ui.set_clip_rect(r);
            let inner = self.world(ui, i, r, &[sub]);
            if self.chrome_button(ui, r.right_top() + vec2(-3.0, 3.0) * p, &ICON_CLOSE, tr("Kapat (Esc)", "Close (Esc)")) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            let foot = 24.0 * p;
            // Odin'in uyarısı
            let oath = ui.painter().layout(data::oath().into(), FontId::proportional(11.0 * p), GOLD[0], inner.width() - 16.0 * p);
            let high = oath.size().y + 7.0 * p;
            let line = inner.bottom() - foot - high;
            ui.painter().add(fill(Rect::from_min_size(pos2(inner.left() + 8.0 * p, line + 2.0 * p), vec2(inner.width() - 16.0 * p, p)), GOLD[2]));
            ui.painter().galley(pos2(inner.left() + 8.0 * p, line + 5.0 * p), oath, GOLD[0]);
            let foot = foot + high;
            let area = Rect::from_min_max(inner.min + vec2(8.0, 8.0) * p, inner.max - vec2(8.0 * p, foot));
            ui.scope_builder(UiBuilder::new().max_rect(area).id_salt("govde"), |ui| {
                ui.set_clip_rect(area.expand(2.0 * p));
                k.apply(ui);
                if i == 0 {
                    self.huginn(ui, now);
                } else {
                    self.muninn(ui, now);
                }
            });
            let foot = foot - high;
            let area = Rect::from_min_max(pos2(inner.left() + 8.0 * p, inner.bottom() - foot + 3.0 * p), inner.max - vec2(8.0, 3.0) * p);
            ui.scope_builder(UiBuilder::new().max_rect(area).layout(Layout::left_to_right(Align::Center)), |ui| {
                k.apply(ui);
                if !self.undo_bar(ui, k) {
                    if i == 0 {
                        self.timer_button(ui, k);
                        self.focus_button(ui, k, now);
                    } else {
                        ui.label(k.dim(tr("Enter saklar, Shift+Enter alt satır", "Enter keeps, Shift+Enter new line")));
                    }
                }
            });
            // Pencere çerçevesi: kuşun renginde ince çizgi, kırık köşeler
            let paint = ctx.layer_painter(LayerId::background());
            paint.rect_stroke(all, 0.0, Stroke::new(p, BLACK), StrokeKind::Inside);
            paint.rect_stroke(all.shrink(p), 0.0, Stroke::new(p, k.s.accent_lo), StrokeKind::Inside);
            for c in [r.left_top(), r.right_top() - vec2(3.0 * p, 0.0), r.left_bottom() - vec2(0.0, 3.0 * p), r.right_bottom() - Vec2::splat(3.0 * p)] {
                paint.add(fill(Rect::from_min_size(c, Vec2::splat(3.0 * p)), k.s.accent_lo));
                paint.add(fill(Rect::from_min_size(c + Vec2::splat(p), Vec2::splat(p)), k.s.accent_hi));
            }
        });
    }
}

impl eframe::App for Panel {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.0; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        if !self.styled {
            let i = if self.view == View::Main { 2 } else { self.view as usize };
            if let Some(h) = win::find_title(TITLES[i]) {
                win::style_window(h);
                self.styled = true;
            }
        }
        self.show(ctx);
    }
}

impl Panel {
    fn show(&mut self, ctx: &Context) {
        self.refresh();
        // Pencere başka ölçekli bir ekrana taşınırsa çizim ve pencere birlikte uyarlanır.
        let p = art_pixel(ctx.pixels_per_point());
        if (p - self.p).abs() > 1e-3 {
            self.p = p;
            setup_style(ctx, p);
            let room = ctx.input(|i| i.viewport().monitor_size).map_or(f32::INFINITY, |s| s.y - 48.0);
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(window_size(self.view, p, room)));
        }
        // Öndeyken sahne canlı; arkadayken yalnızca saat ve kayıtlar tazelenir.
        let live = if self.view == View::Main { 125 } else { 333 };
        let ms = if ctx.input(|i| i.focused) { live } else { 1000 };
        ctx.request_repaint_after(std::time::Duration::from_millis(ms));
        // Esc sırayla: sürüklemeyi bırakır, düzenlemeden çıkar, küçük pencereyi kapatır.
        if self.drag.is_none() && ctx.input(|i| i.key_pressed(Key::Escape)) && self.edit.take().is_none() && self.view != View::Main {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        let now = data::now();
        match self.view {
            View::Main => self.main_view(ctx, now),
            View::Huginn => self.small_view(ctx, 0, now),
            View::Muninn => self.small_view(ctx, 1, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arayüzü pencere açmadan çalıştırır; yazıyı bulup üstüne tıklar.
    struct Ui {
        ctx: Context,
        p: Panel,
        shapes: Vec<epaint::ClippedShape>,
        time: f64,
    }
    impl Ui {
        fn new(view: View) -> Self {
            let ctx = Context::default();
            let p = Panel::new(&ctx, view, 1.0);
            let mut u = Self { ctx, p, shapes: vec![], time: 0.0 };
            u.step(vec![]);
            u.step(vec![]);
            u
        }
        fn step(&mut self, events: Vec<Event>) {
            self.time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1164.0, 864.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let p = &mut self.p;
            self.shapes = self.ctx.run(input, |c| p.show(c)).shapes;
        }
        fn find(&self, text: &str) -> Option<Pos2> {
            fn look(s: &Shape, text: &str) -> Option<Pos2> {
                match s {
                    Shape::Text(t) if t.galley.text() == text => Some(t.visual_bounding_rect().center()),
                    Shape::Vec(v) => v.iter().find_map(|s| look(s, text)),
                    _ => None,
                }
            }
            self.shapes.iter().find_map(|s| look(&s.shape, text))
        }
        fn click(&mut self, text: &str) {
            let pos = self.find(text).unwrap_or_else(|| panic!("ekranda yok: {text}"));
            self.step(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.step(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }]);
            }
            self.step(vec![]);
        }
        /// `drop`: true bırakır, false Esc ile vazgeçer.
        fn drag(&mut self, from: Pos2, to: Pos2, drop: bool) {
            let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
            self.step(vec![Event::PointerMoved(from)]);
            self.step(vec![button(from, true)]);
            for n in 1..=6 {
                self.step(vec![Event::PointerMoved(from + (to - from) * (n as f32 / 6.0))]);
            }
            assert!(self.p.drag.is_some(), "sürükleme başlamadı");
            if !drop {
                self.step(vec![Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            }
            self.step(vec![button(to, false)]);
            self.step(vec![]);
            assert!(self.p.drag.is_none());
        }
        fn write(&mut self, text: &str) {
            self.step(vec![Event::Text(text.into())]);
        }
        fn key(&mut self, key: Key) {
            self.step(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
            self.step(vec![]);
        }
        fn enter(&mut self) {
            self.key(Key::Enter);
        }
    }

    #[test]
    fn arayuz_akisi() {
        let _g = data::TEST_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("hm-ui-{}", std::process::id()));
        std::env::set_var("HUGINN_VERI", &dir);

        // Küçük pencere açılınca imleç hazır; Enter ekler, arka arkaya yazılabilir.
        let mut u = Ui::new(View::Huginn);
        u.write("Şeker al");
        u.enter();
        u.write("Ödev");
        u.enter();
        let t = data::load().unwrap().tasks;
        assert_eq!(t.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Şeker al", "Ödev"]);

        // İlk açılışta hikâye gelir, kapatılınca bir daha kendiliğinden çıkmaz.
        let mut u = Ui::new(View::Main);
        (0..12).for_each(|_| u.step(vec![]));
        u.click("Ekle");
        u.click("Hoş geldiniz");
        assert!(data::load().unwrap().story_seen);
        let mut u = Ui::new(View::Main);
        (0..12).for_each(|_| u.step(vec![]));
        assert!(u.find("Hoş geldiniz").is_none());
        // Bilgi kartı ve oradan hikâye
        u.click("i");
        (0..12).for_each(|_| u.step(vec![]));
        u.click("Hikâyeyi oku");
        (0..12).for_each(|_| u.step(vec![]));
        u.click("Hoş geldiniz");
        assert!(u.find("Hoş geldiniz").is_none());
        // Saat ve gün ile ekleme; hatalı saatle eklenmez.
        u.click("Ne yapacaksın?");
        u.write("Sınav");
        u.click("›");
        u.click("Saat");
        u.write("99");
        u.click("Ekle");
        assert_eq!(data::load().unwrap().tasks.len(), 2);
        u.p.time = "9.30".into();
        u.step(vec![]);
        u.click("Ekle");
        let d = data::load().unwrap();
        assert_eq!(d.tasks[2].time, data::parse_time("9:30"));
        assert_eq!(d.tasks[2].date, data::now().date() + Duration::days(1));

        // Silme ve geri alma
        u.click("Sil");
        assert_eq!(data::load().unwrap().tasks.len(), 2);
        u.click("Geri al");
        assert_eq!(data::load().unwrap().tasks.len(), 3);

        // Not ekleme ve Türkçe arama
        u.click("Neyi aklımda tutayım?");
        u.write("Işık faturası");
        u.enter();
        assert_eq!(data::load().unwrap().notes[0].text, "Işık faturası");
        u.click("Hafızada ara");
        u.write("ışık");
        u.step(vec![]);
        assert!(u.find("Işık faturası").is_some());
        u.write("x");
        u.step(vec![]);
        assert!(u.find("Işık faturası").is_none());

        // Sürükleyerek sıralama: ilk görev ikincinin altına, sonra Esc ile vazgeçme.
        let mut u = Ui::new(View::Huginn);
        let titles = |list: &Ui| {
            let d = data::load().unwrap();
            list.p.rows.iter().map(|r| d.tasks.iter().find(|t| t.id == r.1).unwrap().title.clone()).collect::<Vec<_>>()
        };
        assert_eq!(titles(&u), ["Şeker al", "Ödev", "Sınav"]);
        let grip = |u: &Ui, n: usize| u.p.rows[n].2.left_center() + vec2(8.0, 0.0);
        let (from, to) = (grip(&u, 0), grip(&u, 1));
        u.drag(from, to, true);
        assert_eq!(titles(&u), ["Ödev", "Şeker al", "Sınav"]);
        u.drag(from, to, false);
        assert_eq!(titles(&u), ["Ödev", "Şeker al", "Sınav"]);
        // Başka günün altına bırakılan görev kendi gününde kalır.
        let last = grip(&u, 2) + vec2(0.0, 60.0);
        u.drag(from, last, true);
        assert_eq!(titles(&u), ["Şeker al", "Ödev", "Sınav"]);
        // Notlar; kalıcı mı diye yeni pencerede de bakılır.
        data::update(|d| ["iki", "üç"].iter().for_each(|t| d.add_note(t, data::now()))).unwrap();
        let mut u = Ui::new(View::Muninn);
        let (from, to) = (grip(&u, 2), grip(&u, 0));
        u.drag(from, to, true);
        let texts = || data::load().unwrap().notes.iter().rev().map(|n| n.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(), ["Işık faturası", "üç", "iki"]);
        u.click("Sil");
        u.click("Geri al");
        assert_eq!(texts(), ["Işık faturası", "üç", "iki"]);

        // Not düzenleme: Enter kaydeder, Esc vazgeçer ve pencere açık kalır; boş kaydedilmez.
        u.click("Düzenle");
        u.write(" ödendi");
        u.enter();
        assert_eq!(texts(), ["Işık faturası ödendi", "üç", "iki"]);
        u.click("Düzenle");
        u.write(" mi");
        u.key(Key::Escape);
        assert!(u.find("Kaydet").is_none());
        assert_eq!(texts()[0], "Işık faturası ödendi");
        u.click("Düzenle");
        u.p.edit.as_mut().unwrap().text = "  ".into();
        u.enter();
        u.click("Vazgeç");
        assert_eq!(texts()[0], "Işık faturası ödendi");
        // Görev düzenleme: yazı, gün ve saat; hatalı saat kaydedilmez.
        let mut u = Ui::new(View::Huginn);
        u.click("Düzenle");
        u.write(" ve çay");
        let id = u.p.edit.as_ref().unwrap().id;
        u.p.edit.as_mut().unwrap().time = "99".into();
        u.step(vec![]);
        u.click("Kaydet");
        assert!(u.p.edit.is_some());
        let e = u.p.edit.as_mut().unwrap();
        (e.time, e.date) = ("8.15".into(), e.date + Duration::days(1));
        u.step(vec![]);
        u.click("Kaydet");
        let d = data::load().unwrap();
        let t = d.tasks.iter().find(|t| t.id == id).unwrap();
        assert_eq!((t.title.as_str(), t.time, t.date), ("Şeker al ve çay", data::parse_time("8:15"), data::now().date() + Duration::days(1)));
        // Başka kutuya geçince yarım kalan düzenleme kaydedilir.
        u.click("Düzenle");
        u.write("ler");
        u.click("Düzenle");
        assert!(data::load().unwrap().tasks.iter().any(|t| t.title == "Ödevler"));
        // Puan: çubuğa tıklayınca seçilir, görev o puanla eklenir; bitince tabloda görünür.
        let mut u = Ui::new(View::Main);
        u.click("Ne yapacaksın?");
        u.write("Zor iş");
        u.step(vec![]);
        u.click("40");
        assert_eq!(u.p.points, 40);
        u.enter();
        let id = data::load().unwrap().tasks.iter().find(|t| t.title == "Zor iş" && t.points == 40).unwrap().id;
        assert_eq!(u.p.points, 10);
        data::update(|d| d.set_done(id, true, data::now())).unwrap();
        u.p.seen = None;
        u.step(vec![]);
        assert!(u.find("00040").is_some());
        // Zamanlayıcı: seç, başlat, ara ver, devam et, bitir.
        let mut u = Ui::new(View::Huginn);
        u.click("Zamanlayıcı");
        u.click("1.30");
        u.click("5");
        u.click("Başlat");
        let timer = || data::load().unwrap().timer;
        let t = timer().unwrap();
        assert_eq!((t.work, t.rest, t.resting, t.paused), (90, 5, false, None));
        assert!(u.find("25 dk odaklan").is_none());
        u.click("Ara ver");
        assert!(timer().unwrap().paused.is_some());
        u.click("Devam et");
        assert!(timer().unwrap().paused.is_none());
        u.click("Bitir");
        assert!(timer().is_none());
        let mut u = Ui::new(View::Main);

        // Ayarlar ve odak
        u.click("Ayarlar");
        u.click("Büyük");
        u.click("Çok");
        let s = data::load().unwrap().settings;
        assert_eq!((s.size, s.flights), (2, 2));
        // Dil anında değişir ve kaydedilir.
        u.click("English");
        assert_eq!(data::load().unwrap().settings.lang, 1);
        u.click("Back");
        assert!(u.find("What will you do?").is_some() && u.find("Ne yapacaksın?").is_none());
        u.click("Settings");
        u.click("Türkçe");
        u.click("Geri dön");
        u.click("25 dk odaklan");
        assert!(data::load().unwrap().focus_active(data::now()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Pencere açmadan ekran görüntüsü: `HUGINN_RESIM=<klasör> cargo test resimler -- --ignored`
    /// Klasörde `veri/veri.json` bulunmalı.
    #[test]
    #[ignore]
    fn resimler() {
        let _g = data::TEST_LOCK.lock().unwrap();
        let dir = std::env::var("HUGINN_RESIM").unwrap();
        std::env::set_var("HUGINN_VERI", format!("{dir}/veri"));
        const K: f32 = 1.25;
        let p = art_pixel(K);
        for (lang, (name, view, card, settings)) in (0..2).flat_map(|l| [
            ("ana", View::Main, Card::None, false),
            ("ayar", View::Main, Card::None, true),
            ("hikaye", View::Main, Card::Story, false),
            ("bilgi", View::Main, Card::Info, false),
            ("h", View::Huginn, Card::None, false),
            ("m", View::Muninn, Card::None, false),
            ("h_tut", View::Huginn, Card::None, false),
            ("m_tut", View::Muninn, Card::None, false),
            ("h_yaz", View::Huginn, Card::None, false),
            ("h_sec", View::Huginn, Card::None, false),
            ("h_say", View::Huginn, Card::None, false),
            ("ana_sec", View::Main, Card::None, false),
            ("ana_say", View::Main, Card::None, false),
            ("ana_duz", View::Main, Card::None, false),
            ("h_duz", View::Huginn, Card::None, false),
            ("m_duz", View::Muninn, Card::None, false),
        ].map(|c| (l, c))) {
            data::update(|d| d.settings.lang = lang).unwrap();
            let size = window_size(view, p, f32::INFINITY) / p;
            let ctx = Context::default();
            let input = |t: f64| {
                let mut i = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size * p)), time: Some(t), ..Default::default() };
                i.viewports.get_mut(&ViewportId::ROOT).unwrap().native_pixels_per_point = Some(K);
                i
            };
            let _ = ctx.run(input(0.0), |_| {});
            let mut panel = Panel::new(&ctx, view, K);
            (panel.settings, panel.card) = (settings, card);
            panel.timer = name.ends_with("_sec");
            if name.ends_with("_yaz") {
                (panel.title, panel.points) = ("Proje sunumunu hazırla".into(), 35);
            }
            if name.ends_with("_say") {
                panel.data.start_timer(60, 10, data::now() - Duration::seconds(1063));
            }
            if name.ends_with("_duz") {
                let d = &panel.data;
                let t = d.tasks.iter().find(|t| t.date == data::now().date() && t.done.is_none());
                panel.edit = Some(if view == View::Muninn { Edit::note(d.notes.last().unwrap()) } else { Edit::task(t.unwrap()) });
            }
            let mut tex = std::collections::HashMap::<TextureId, (ColorImage, bool)>::new();
            let mut out = None;
            for n in 1..11 {
                let mut i = input(n as f64 * 0.4);
                if name.ends_with("_tut") && n > 5 {
                    // Bir kutuyu tutup aşağı sürüklerken
                    let row = if view == View::Huginn { 1 } else { 0 };
                    let at = panel.rows[row].2.left_center() + vec2(8.0, (n as f32 - 7.0).max(0.0) * 17.0);
                    i.events.push(Event::PointerMoved(at));
                    if n == 7 {
                        i.events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE });
                    }
                }
                let o = ctx.run(i, |c| panel.show(c));
                for (id, d) in &o.textures_delta.set {
                    let img = match &d.image {
                        ImageData::Color(c) => (**c).clone(),
                        ImageData::Font(f) => ColorImage { size: f.size, pixels: f.srgba_pixels(None).collect() },
                    };
                    match d.pos {
                        None => drop(tex.insert(*id, (img, d.options.wrap_mode == TextureWrapMode::Repeat))),
                        Some([x, y]) => {
                            let to = &mut tex.get_mut(id).unwrap().0;
                            for j in 0..img.size[1] {
                                for i in 0..img.size[0] {
                                    to[(x + i, y + j)] = img[(i, j)];
                                }
                            }
                        }
                    }
                }
                out = Some(o);
            }
            let o = out.unwrap();
            let (w, h) = ((size.x * p * K).round() as usize, (size.y * p * K).round() as usize);
            let mut px = vec![[0f32; 3]; w * h];
            for prim in ctx.tessellate(o.shapes, K) {
                let epaint::Primitive::Mesh(m) = prim.primitive else { continue };
                let (img, repeat) = &tex[&m.texture_id];
                let clip = prim.clip_rect * K;
                for t in m.indices.chunks(3) {
                    let v = [0, 1, 2].map(|i| m.vertices[t[i] as usize]);
                    let q = v.map(|v| v.pos * K);
                    let cross = |a: Pos2, b: Pos2, c: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
                    let area = cross(q[0], q[1], q[2]);
                    if area == 0.0 {
                        continue;
                    }
                    let r = Rect::from_points(&q).intersect(clip);
                    for y in r.top().floor().max(0.0) as usize..(r.bottom().ceil().max(0.0) as usize).min(h) {
                        for x in r.left().floor().max(0.0) as usize..(r.right().ceil().max(0.0) as usize).min(w) {
                            let c = pos2(x as f32 + 0.5, y as f32 + 0.5);
                            let b = [cross(q[1], q[2], c) / area, cross(q[2], q[0], c) / area, cross(q[0], q[1], c) / area];
                            // Ortak kenar iki kez boyanmasın
                            let inside = (0..3).all(|i| b[i] > 1e-5 || (b[i] > -1e-5 && i != 1));
                            if !inside || !clip.contains(c) {
                                continue;
                            }
                            let at = |f: fn(&epaint::Vertex) -> f32| (0..3).map(|i| f(&v[i]) * b[i]).sum::<f32>();
                            let pick = |u: f32, n: usize| {
                                let i = (u * n as f32).floor() as i64;
                                (if *repeat { i.rem_euclid(n as i64) } else { i.clamp(0, n as i64 - 1) }) as usize
                            };
                            let s = img[(pick(at(|v| v.uv.x), img.size[0]), pick(at(|v| v.uv.y), img.size[1]))];
                            let col = v[0].color;
                            let a = s.a() as f32 * col.a() as f32 / 65025.0;
                            for n in 0..3 {
                                let d = &mut px[y * w + x][n];
                                *d = s[n] as f32 * col[n] as f32 / 255.0 + *d * (1.0 - a);
                            }
                        }
                    }
                }
            }
            let bytes: Vec<u8> = px.iter().flatten().map(|v| *v as u8).collect();
            let f = std::fs::File::create(format!("{dir}/n_{name}{lang}.png")).unwrap();
            let mut e = png::Encoder::new(f, w as u32, h as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header().unwrap().write_image_data(&bytes).unwrap();
        }
    }
}
