//! Sürekli çalışan kısım: görev çubuğundaki kuşlar, konuşma balonu, hatırlatma.
//! Tarayıcı motoru ya da ekran kartı kullanmaz; yalnızca kare değişince çizer.

use crate::{
    data::{self, tr, Data, Ring, Who},
    win::*,
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    process::Child,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    System::SystemInformation::GetTickCount,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

// Kare tablosu: 14 sütun, üst sıra Huginn, alt sıra Muninn.
const CELL_W: usize = 232;
const CELL_H: usize = 248;
const FEET_Y: f64 = 218.0;
const HEAD_Y: f64 = 60.0;
const FRAMES: usize = 14;
const COLORS: [u32; 2] = [0x4fd8d2, 0xb98aff];
const NAMES: [&str; 2] = ["Huginn", "Muninn"];

enum Ev {
    Down(usize),
    Move,
    Up,
    Menu,
    BubbleClick(usize, i32, i32),
    Tray(u32),
    Reload,
    Open,
    Quit,
    Caw(usize),
    TaskbarCreated,
    Screen,
}
thread_local! {
    static EVENTS: RefCell<Vec<Ev>> = const { RefCell::new(Vec::new()) };
    static TASKBAR_MSG: RefCell<u32> = const { RefCell::new(0) };
}

/// Pencere yordamı yalnızca olay biriktirir; iş ana döngüde yapılır.
unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let id = GetWindowLongPtrW(h, GWLP_USERDATA);
    let ev = match (id, m) {
        (1 | 2, WM_LBUTTONDOWN) => {
            SetCapture(h);
            Some(Ev::Down(id as usize - 1))
        }
        (1 | 2, WM_MOUSEMOVE) => Some(Ev::Move),
        (1 | 2, WM_LBUTTONUP) => {
            ReleaseCapture();
            Some(Ev::Up)
        }
        (1 | 2, WM_RBUTTONUP) => Some(Ev::Menu),
        (3 | 4, WM_LBUTTONUP) => Some(Ev::BubbleClick(id as usize - 3, (l & 0xffff) as i16 as i32, (l >> 16) as i16 as i32)),
        (1..=4, WM_MOUSEACTIVATE) => return MA_NOACTIVATE as LRESULT,
        (0, MSG_TRAY) => Some(Ev::Tray(l as u32)),
        (0, MSG_RELOAD) => Some(Ev::Reload),
        (0, MSG_OPEN) => Some(Ev::Open),
        (0, MSG_QUIT) => Some(Ev::Quit),
        (0, WM_ENDSESSION) if w != 0 => Some(Ev::Quit),
        (0, MSG_CAW) => Some(Ev::Caw(w.min(1))),
        (0, WM_DISPLAYCHANGE) => Some(Ev::Screen),
        (0, _) if m >= 0xC000 && TASKBAR_MSG.with(|t| *t.borrow() == m) => Some(Ev::TaskbarCreated),
        _ => None,
    };
    match ev {
        Some(e) => {
            EVENTS.with(|q| q.borrow_mut().push(e));
            0
        }
        None => DefWindowProcW(h, m, w, l),
    }
}

struct Rng(u64);
impl Rng {
    fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.f()
    }
}

/// Kareleri ekran ölçeğine bir kez indirger; sonrası düz kopyalama.
struct Sprites {
    frames: Vec<Vec<u32>>,
    w: usize,
    h: usize,
    scale: f64,
}
impl Sprites {
    fn new(scale: f64) -> Self {
        let mut r = png::Decoder::new(&include_bytes!("../assets/kuzgunlar.png")[..]).read_info().expect("kare tablosu");
        let mut buf = vec![0; r.output_buffer_size()];
        r.next_frame(&mut buf).expect("kare tablosu");
        let stride = r.info().width as usize;
        let (w, h) = ((CELL_W as f64 * scale).round() as usize, (CELL_H as f64 * scale).round() as usize);
        let mut frames = Vec::with_capacity(2 * FRAMES);
        for f in 0..2 * FRAMES {
            let (ox, oy) = ((f % FRAMES) * CELL_W, f / FRAMES * CELL_H);
            let mut out = Vec::with_capacity(w * h);
            for y in 0..h {
                for x in 0..w {
                    // Alan ortalaması, alfa ile çarpılmış renkler üzerinde.
                    let span = |i: usize, n: usize, m: usize| (i as f64 * m as f64 / n as f64, (i + 1) as f64 * m as f64 / n as f64);
                    let ((x0, x1), (y0, y1)) = (span(x, w, CELL_W), span(y, h, CELL_H));
                    let mut s = [0f64; 4];
                    for sy in y0 as usize..(y1.ceil() as usize).min(CELL_H) {
                        let wy = (y1.min(sy as f64 + 1.0) - y0.max(sy as f64)).max(0.0);
                        for sx in x0 as usize..(x1.ceil() as usize).min(CELL_W) {
                            let k = wy * (x1.min(sx as f64 + 1.0) - x0.max(sx as f64)).max(0.0);
                            let p = &buf[((oy + sy) * stride + ox + sx) * 4..][..4];
                            let a = p[3] as f64 / 255.0;
                            for c in 0..3 {
                                s[c] += k * a * p[c] as f64;
                            }
                            s[3] += k * p[3] as f64;
                        }
                    }
                    let n = (x1 - x0) * (y1 - y0);
                    let v = s.map(|v| (v / n).round().min(255.0) as u32);
                    out.push(v[3] << 24 | v[0] << 16 | v[1] << 8 | v[2]);
                }
            }
            frames.push(out);
        }
        Self { frames, w, h, scale }
    }
}

/// Silueti yumuşatıp kuşun renginde bir hale çıkarır (alfa ile çarpılmış).
fn halo(src: &[u32], (w, h): (usize, usize), pad: usize, flip: bool, color: u32, out: &mut [u32]) {
    let (gw, gh) = (w + 2 * pad, h + 2 * pad);
    let mut a = vec![0f32; gw * gh];
    for y in 0..h {
        for x in 0..w {
            let sx = if flip { w - 1 - x } else { x };
            a[(y + pad) * gw + x + pad] = (src[y * w + sx] >> 24) as f32 / 255.0;
        }
    }
    // Üç kutu bulanıklığı, Gauss'a çok yakın ve ucuz.
    let r = (pad / 3).max(1);
    let mut line = Vec::new();
    let mut blur = |a: &mut [f32], start: usize, step: usize, n: usize| {
        line.clear();
        line.extend((0..n).map(|i| a[start + i * step]));
        let mut sum: f32 = line[..r.min(n)].iter().sum();
        for i in 0..n {
            if i + r < n {
                sum += line[i + r];
            }
            if i > r {
                sum -= line[i - r - 1];
            }
            a[start + i * step] = sum.max(0.0) / (2 * r + 1) as f32;
        }
    };
    for _ in 0..3 {
        (0..gh).for_each(|y| blur(&mut a, y * gw, 1, gw));
        (0..gw).for_each(|x| blur(&mut a, x, gw, gh));
    }
    for (o, v) in out.iter_mut().zip(a) {
        let v = (v * 1.15).min(1.0) * 0.8;
        let m = |s: u32| ((color >> s & 0xff) as f32 * v) as u32;
        *o = ((v * 255.0) as u32) << 24 | m(16) << 16 | m(8) << 8 | m(0);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Pose {
    Perch,
    Fly,
    Walk,
    Talk,
    Preen,
    Sleep,
    Scroll,
}
fn frame(p: Pose, ms: u128) -> usize {
    match p {
        Pose::Fly => 6 + [0, 1, 2, 3, 4, 4, 3, 2, 1, 0][(ms / 52 % 10) as usize],
        Pose::Walk => 4 + (ms / 190 % 2) as usize,
        Pose::Talk => [3, 0, 3, 3, 0, 3, 0, 0, 3, 0][(ms / 130 % 10) as usize],
        Pose::Sleep => 11,
        Pose::Preen => 12,
        Pose::Scroll => 13,
        Pose::Perch if ms % 4200 > 4050 => 2,
        Pose::Perch => (ms / 900 % 2) as usize,
    }
}

struct Flight {
    p: [(f64, f64); 4],
    t0: Instant,
    secs: f64,
    /// true ise ekran dışında kalır, dönüşü ayrıca planlanır
    away: bool,
}

struct Bird {
    layer: Layer,
    /// Tünerken yayılan ışık: kuşun arkasında, tıklamayı geçiren ayrı katman.
    glow: Layer,
    glow_level: f64,
    glow_shape: (usize, bool),
    glow_shown: (i32, i32, u8),
    x: f64,
    y: f64,
    pose: Pose,
    pose_until: Option<Instant>,
    flip: bool,
    flight: Option<Flight>,
    walk_to: Option<f64>,
    away: bool,
    back_at: Option<Instant>,
    next_act: Instant,
    shown: (usize, bool),
    pos: (i32, i32),
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Started(u64),
    Done(u64),
    Snooze(u64),
    /// Zamanlayıcıya ara ver
    Pause,
    StopTimer,
    Close,
}
struct Bubble {
    bird: usize,
    text: String,
    buttons: Vec<(&'static str, Act)>,
    hits: Vec<(RECT, Act)>,
    until: Instant,
    size: (i32, i32),
}
/// Uçuş bitince söylenecek söz.
struct Pending {
    text: String,
    buttons: Vec<(&'static str, Act)>,
    secs: u64,
    pose: Pose,
}

/// Sırayla söylenecek sözler; bir adımda iki kuş birlikte konuşabilir.
struct Step {
    lines: Vec<(usize, String)>,
    /// Huginn'in balonundaki düğmeler
    buttons: Vec<(&'static str, Act)>,
    secs: u64,
    caw: bool,
}

struct Core {
    data: Data,
    main: HWND,
    birds: [Bird; 2],
    bubble_layers: [Layer; 2],
    bubbles: [Option<Bubble>; 2],
    pending: [Option<Pending>; 2],
    script: VecDeque<Step>,
    sprites: Sprites,
    dpi: f64,
    rng: Rng,
    start: Instant,
    drag: Option<(usize, POINT, bool)>,
    panels: [Option<Child>; 3],
    sound_buf: Vec<u8>,
    perch: RECT,
    hidden: bool,
    asleep: bool,
    focusing: bool,
    /// Açılıştaki ilk geliş; bu sırada ikisi de gaklar.
    arriving: bool,
    next_slow: Instant,
    slow_n: u32,
    greet_at: Instant,
    /// Huginn'in Odin uyarısı sırada mı; her açılışta ve uykudan uyanınca söyler.
    oath: bool,
    last_slow: chrono::NaiveDateTime,
    quit: bool,
}

fn rect_of(h: HWND) -> RECT {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(h, &mut r) };
    r
}

/// Kuşların tüneyebileceği aralık: görev çubuğunun üst kenarı, saat bölümüne kadar.
fn perch_area() -> RECT {
    unsafe {
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let bar = FindWindowW(wide("Shell_TrayWnd").as_ptr(), null());
        let mut r = RECT { left: 0, top: sh, right: sw, bottom: sh };
        if !bar.is_null() {
            let b = rect_of(bar);
            // Çubuk altta ve görünürse onun üstü; gizli ya da başka kenardaysa ekranın altı.
            if b.right - b.left > b.bottom - b.top && b.top > sh / 2 && b.top < sh - 8 {
                r = b;
                let tray = FindWindowExW(bar, null_mut(), wide("TrayNotifyWnd").as_ptr(), null());
                if !tray.is_null() && rect_of(tray).left > r.left + 400 {
                    r.right = rect_of(tray).left;
                }
            }
        }
        r
    }
}

/// Tam ekran oyun, film ya da sunum var mı?
fn fullscreen() -> bool {
    unsafe {
        let f = GetForegroundWindow();
        if f.is_null() || IsZoomed(f) != 0 {
            return false;
        }
        let mut c = [0u16; 64];
        let n = GetClassNameW(f, c.as_mut_ptr(), 64) as usize;
        let c = String::from_utf16_lossy(&c[..n]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", CLASS].contains(&c.as_str()) || c.starts_with("Windows.UI.Core") || c.starts_with("Xaml") {
            return false;
        }
        let r = rect_of(f);
        r.left <= 0 && r.top <= 0 && r.right >= GetSystemMetrics(SM_CXSCREEN) && r.bottom >= GetSystemMetrics(SM_CYSCREEN)
    }
}
fn idle_secs() -> u32 {
    unsafe {
        let mut i = LASTINPUTINFO { cbSize: 8, dwTime: 0 };
        GetLastInputInfo(&mut i);
        GetTickCount().wrapping_sub(i.dwTime) / 1000
    }
}

fn bird_scale(size: u8, dpi: f64) -> f64 {
    [0.42, 0.55, 0.72][size.min(2) as usize] * dpi
}

pub fn run(open_panel: bool) {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(CLASS);
        let mut wc: WNDCLASSW = std::mem::zeroed();
        wc.lpfnWndProc = Some(wndproc);
        wc.hInstance = instance();
        wc.lpszClassName = class.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
        RegisterClassW(&wc);
        TASKBAR_MSG.with(|t| *t.borrow_mut() = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let main = CreateWindowExW(0, class.as_ptr(), wide(CORE_TITLE).as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), instance(), null());
        // Klasör taşındıysa otomatik açılış eski yeri göstermesin.
        if autostart() && std::env::var_os("HUGINN_VERI").is_none() {
            set_autostart(true);
        }
        let mut core = Core::new(main);
        core.tray(NIM_ADD);
        if open_panel {
            core.open(2);
        }
        core.main_loop();
        core.tray(NIM_DELETE);
        PlaySoundW(null(), null_mut(), 0);
    }
}

impl Core {
    fn new(main: HWND) -> Self {
        let now = Instant::now();
        let data = data::load().unwrap_or_default();
        let dpi = unsafe { GetDpiForSystem() } as f64 / 96.0;
        let sprites = Sprites::new(bird_scale(data.settings.size, dpi));
        let perch = perch_area();
        let mut rng = Rng(unsafe { GetTickCount() } as u64 * 2_654_435_761 + 1);
        let mut bird = |id: isize, wait: f64| Bird {
            glow: Layer::click_through(),
            glow_level: 0.0,
            glow_shape: (99, false),
            glow_shown: (0, 0, 0),
            layer: Layer::new(id),
            x: if id == 1 { -150.0 } else { perch.right as f64 + 400.0 },
            y: perch.top as f64 * 0.35,
            pose: Pose::Perch,
            pose_until: None,
            flip: false,
            flight: None,
            walk_to: None,
            away: true,
            back_at: Some(now + Duration::from_millis(300 * id as u64)),
            next_act: now + Duration::from_secs_f64(wait + rng.range(0.0, 10.0)),
            shown: (99, false),
            pos: (i32::MIN, 0),
        };
        let birds = [bird(1, 20.0), bird(2, 30.0)];
        let mut c = Self {
            main,
            birds,
            bubble_layers: [Layer::new(3), Layer::new(4)],
            bubbles: [None, None],
            pending: [None, None],
            script: VecDeque::new(),
            sprites,
            dpi,
            rng,
            start: now,
            drag: None,
            panels: [None, None, None],
            sound_buf: vec![],
            perch,
            hidden: false,
            asleep: false,
            focusing: data.focus_active(data::now()),
            arriving: true,
            next_slow: now,
            slow_n: 0,
            greet_at: now + Duration::from_secs(4),
            oath: true,
            last_slow: data::now(),
            quit: false,
            data,
        };
        for b in &mut c.birds {
            b.layer.resize(c.sprites.w as i32, c.sprites.h as i32);
            b.glow.show(true);
            b.layer.show(true);
        }
        c
    }

    fn main_loop(&mut self) {
        while !self.quit {
            unsafe {
                let mut m: MSG = std::mem::zeroed();
                while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            for e in EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut())) {
                self.event(e);
            }
            let wait = self.tick(Instant::now());
            unsafe { MsgWaitForMultipleObjects(0, null(), 0, wait, QS_ALLINPUT) };
        }
    }

    // ---- olaylar ----

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Down(i) => {
                let mut p = POINT { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut p) };
                self.drag = Some((i, p, false));
            }
            Ev::Move => {
                if let Some((i, p0, moved)) = self.drag {
                    let mut p = POINT { x: 0, y: 0 };
                    unsafe { GetCursorPos(&mut p) };
                    if moved || (p.x - p0.x).abs() + (p.y - p0.y).abs() > 6 {
                        let b = &mut self.birds[i];
                        b.flight = None;
                        b.walk_to = None;
                        b.pose = Pose::Fly;
                        b.x = p.x as f64;
                        b.y = p.y as f64 + 60.0 * self.sprites.scale;
                        self.drag = Some((i, p0, true));
                    }
                }
            }
            Ev::Up => {
                if let Some((i, _, moved)) = self.drag.take() {
                    if moved {
                        let x = self.birds[i].x;
                        let x = self.clamp_x(x);
                        self.fly_to(i, x, 0.15);
                    } else {
                        self.caw(i);
                        self.talk(i, 1.1);
                        self.open(i);
                    }
                }
            }
            Ev::Menu => self.menu(),
            Ev::Tray(l) => match l {
                WM_LBUTTONUP => self.open(2),
                WM_RBUTTONUP => self.menu(),
                _ => {}
            },
            Ev::BubbleClick(i, x, y) => {
                let act = self.bubbles[i].as_ref().and_then(|b| {
                    let hit = b.hits.iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom);
                    // Düğmesiz balona tıklamak onu kapatır.
                    hit.map(|h| h.1).or(b.buttons.is_empty().then_some(Act::Close))
                });
                if let Some(a) = act {
                    self.act(i, a);
                }
            }
            Ev::Reload => self.reload(),
            Ev::Open => self.open(2),
            Ev::Caw(i) => {
                self.caw(i);
                self.talk(i, 1.0);
            }
            Ev::Quit => self.quit = true,
            Ev::TaskbarCreated => {
                self.tray(NIM_ADD);
                self.relocate();
            }
            Ev::Screen => self.relocate(),
        }
    }

    fn act(&mut self, who: usize, a: Act) {
        let now = data::now();
        self.close_bubble(who);
        // Kazancı ve övgüyü `news` söyler.
        self.next_slow = Instant::now();
        let reply = match a {
            Act::Started(id) => {
                self.save(|d| {
                    if let Some(t) = d.task_mut(id) {
                        t.stage = 3;
                    }
                });
                Some((0, data::oath().to_string()))
            }
            Act::Done(id) => {
                self.save(|d| d.set_done(id, true, now));
                None
            }
            Act::Snooze(id) => {
                self.save(|d| d.snooze(id, now));
                let n = self.data.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.postponed);
                Some(if n >= 3 { (1, if data::en() { format!("Noted. You have put this off {n} times.") } else { format!("Not ettim. Bu {n}. erteleme.") }) } else { (0, tr("Peki, 10 dakika sonra gelirim.", "All right, I will be back in 10 minutes.").to_string()) })
            }
            Act::Pause => {
                self.save(|d| d.toggle_timer(now));
                Some((0, tr("Ara verdik, süre durdu. Devam etmek için bana tıkla.", "We paused and the clock has stopped. Click me to go on.").to_string()))
            }
            Act::StopTimer => {
                self.save(|d| d.timer = None);
                Some((0, tr("Burada bitirdik. Ellerine sağlık.", "We stop here. Well done.").to_string()))
            }
            Act::Close => None,
        };
        if let Some((b, t)) = reply {
            self.say(b, t, vec![], 6, Pose::Talk);
        }
    }

    fn save(&mut self, f: impl FnOnce(&mut Data)) {
        if let Ok((d, _)) = data::update(f) {
            self.data = d;
        }
    }

    fn reload(&mut self) {
        let Ok(d) = data::load() else { return };
        let size = self.data.settings.size != d.settings.size;
        let lang = self.data.settings.lang != d.settings.lang;
        let started = d.timer.as_ref().filter(|_| self.data.timer.is_none()).map(|t| t.work);
        self.data = d;
        if let Some(w) = started {
            let w = data::span(w);
            let t = if data::en() { format!("We start: {w}. {}", data::oath()) } else { format!("Başladık: {w}. {}", data::oath()) };
            self.script.push_back(Step { lines: vec![(0, t)], buttons: vec![], secs: 8, caw: false });
        }
        if lang {
            self.tray(NIM_MODIFY);
        }
        if size {
            self.sprites = Sprites::new(bird_scale(self.data.settings.size, self.dpi));
            for b in &mut self.birds {
                b.layer.resize(self.sprites.w as i32, self.sprites.h as i32);
                b.shown.0 = 99;
                b.glow_shape.0 = 99;
            }
        }
        // Arayüzden bitirilen ya da silinen görevin balonu ekranda kalmasın.
        for i in 0..2 {
            let stale = self.bubbles[i].as_ref().is_some_and(|b| {
                b.buttons.iter().any(|(_, a)| match a {
                    Act::Started(id) | Act::Done(id) | Act::Snooze(id) => !self.data.tasks.iter().any(|t| t.id == *id && t.done.is_none()),
                    Act::Pause | Act::StopTimer => self.data.timer.as_ref().is_none_or(|t| t.paused.is_some()),
                    Act::Close => false,
                })
            });
            if stale {
                self.close_bubble(i);
            }
        }
        self.next_slow = Instant::now();
    }

    fn relocate(&mut self) {
        self.dpi = unsafe { GetDpiForSystem() } as f64 / 96.0;
        self.perch = perch_area();
        for i in 0..2 {
            if self.birds[i].flight.is_none() && !self.birds[i].away {
                let x = self.clamp_x(self.birds[i].x);
                self.birds[i].x = x;
                self.birds[i].y = self.perch.top as f64;
            }
        }
    }

    /// 0 Huginn penceresi, 1 Muninn penceresi, 2 ana arayüz.
    fn open(&mut self, i: usize) {
        if let Some(c) = &mut self.panels[i] {
            if matches!(c.try_wait(), Ok(None)) {
                if let Some(h) = find_title(crate::panel::TITLES[i]) {
                    unsafe {
                        if i < 2 {
                            // Kuşa ikinci tıklama penceresini kapatır.
                            PostMessageW(h, WM_CLOSE, 0, 0);
                        } else {
                            ShowWindow(h, SW_RESTORE);
                            SetForegroundWindow(h);
                        }
                    }
                }
                return;
            }
        }
        let Ok(exe) = std::env::current_exe() else { return };
        let mut cmd = std::process::Command::new(exe);
        cmd.arg(["--huginn", "--muninn", "--panel"][i]);
        if i < 2 {
            let b = &self.birds[i];
            let top = b.y - (FEET_Y - HEAD_Y) * self.sprites.scale;
            cmd.arg((b.x as i32).to_string()).arg((top as i32).to_string());
        }
        self.panels[i] = cmd.spawn().ok();
        if let Some(c) = &self.panels[i] {
            unsafe { AllowSetForegroundWindow(c.id()) };
        }
    }

    fn menu(&mut self) {
        unsafe {
            let m = CreatePopupMenu();
            let focus = self.data.focus_active(data::now());
            let timer = self.data.timer.as_ref().map(|t| t.paused.is_some());
            let mut items = vec![(1, tr("Arayüzü aç", "Open the app"))];
            if let Some(paused) = timer {
                items.push((5, if paused { tr("Çalışmaya devam et", "Resume the timer") } else { tr("Çalışmaya ara ver", "Pause the timer") }));
                items.push((6, tr("Zamanlayıcıyı bitir", "End the timer")));
            } else {
                items.push((2, if focus { tr("Odaklanmayı bitir", "End focus") } else { tr("25 dakika odaklan", "Focus for 25 minutes") }));
            }
            items.push((3, tr("Uçsunlar", "Let them fly")));
            for (id, t) in items {
                AppendMenuW(m, MF_STRING, id, wide(t).as_ptr());
            }
            AppendMenuW(m, MF_SEPARATOR, 0, null());
            AppendMenuW(m, MF_STRING, 4, wide(tr("Kuzgunları kapat", "Quit")).as_ptr());
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            SetForegroundWindow(self.main);
            let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, p.x, p.y, 0, self.main, null());
            DestroyMenu(m);
            match r {
                1 => self.open(2),
                2 => {
                    self.save(|d| d.focus_until = (!focus).then(|| data::now() + chrono::Duration::minutes(data::FOCUS_MIN)));
                    self.next_slow = Instant::now();
                }
                3 => (0..2).for_each(|i| self.loop_flight(i)),
                4 => self.quit = true,
                5 => self.save(|d| d.toggle_timer(data::now())),
                6 => self.save(|d| d.timer = None),
                _ => {}
            }
        }
    }

    fn tray(&self, msg: u32) {
        unsafe {
            let mut n: NOTIFYICONDATAW = std::mem::zeroed();
            n.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            n.hWnd = self.main;
            n.uID = 1;
            n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
            n.uCallbackMessage = MSG_TRAY;
            let s = GetSystemMetrics(SM_CXSMICON);
            n.hIcon = LoadImageW(instance(), 1 as _, IMAGE_ICON, s, s, 0) as _;
            for (d, c) in n.szTip.iter_mut().zip(wide(tr("Huginn ve Muninn", "Huginn and Muninn"))) {
                *d = c;
            }
            Shell_NotifyIconW(msg, &n);
            if !n.hIcon.is_null() {
                DestroyIcon(n.hIcon);
            }
        }
    }

    // ---- ses ----

    fn caw(&mut self, i: usize) {
        self.play(&[i]);
    }
    /// Kuşların sesini tek akışta sırayla çalar. Ayrı ayrı çalınsa, ses aygıtı
    /// yeni uyanırken ikinci ses birinciyi keserdi.
    fn play(&mut self, order: &[usize]) {
        if !self.data.settings.sound {
            return;
        }
        const HEADER: usize = 44;
        const WAVS: [&[u8]; 2] = [include_bytes!("../assets/huginn.wav"), include_bytes!("../assets/muninn.wav")];
        let v = self.data.settings.volume.clamp(0.0, 1.0);
        unsafe {
            // Çalan ses tamponu kullanıyor olabilir; değiştirmeden önce durdur.
            PlaySoundW(null(), null_mut(), 0);
            // İki kayıt da aynı biçimde (22050 Hz, tek kanal, 16 bit).
            self.sound_buf = WAVS[0][..HEADER].to_vec();
            for &i in order {
                for s in WAVS[i][HEADER..].chunks_exact(2) {
                    let x = i16::from_le_bytes([s[0], s[1]]) as f32 * v;
                    self.sound_buf.extend((x as i16).to_le_bytes());
                }
            }
            let n = self.sound_buf.len() as u32;
            self.sound_buf[4..8].copy_from_slice(&(n - 8).to_le_bytes());
            self.sound_buf[40..44].copy_from_slice(&(n - HEADER as u32).to_le_bytes());
            PlaySoundW(self.sound_buf.as_ptr() as _, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }

    // ---- hareket ----

    fn clamp_x(&self, x: f64) -> f64 {
        let m = 90.0 * self.sprites.scale;
        x.clamp(self.perch.left as f64 + m, (self.perch.right as f64 - m).max(self.perch.left as f64 + m))
    }
    /// Diğer kuşun üstüne konmayan rastgele bir nokta.
    fn free_x(&mut self, i: usize) -> f64 {
        let o = &self.birds[1 - i];
        let other = o.flight.as_ref().map_or(o.walk_to.unwrap_or(o.x), |f| f.p[3].0);
        let (l, r) = (self.perch.left as f64, self.perch.right as f64);
        for _ in 0..20 {
            let x = self.rng.range(l, r);
            let x = self.clamp_x(x);
            if (x - other).abs() > 190.0 * self.sprites.scale {
                return x;
            }
        }
        self.clamp_x(if other > (l + r) / 2.0 { l } else { r })
    }
    fn start_flight(&mut self, i: usize, p: [(f64, f64); 4], away: bool) {
        let len: f64 = p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
        let secs = (len / (520.0 * self.dpi)).clamp(0.9, 7.0);
        let b = &mut self.birds[i];
        b.flight = Some(Flight { p, t0: Instant::now(), secs, away });
        b.pose = Pose::Fly;
        b.pose_until = None;
        b.walk_to = None;
        b.away = false;
        b.back_at = None;
    }
    /// Görev çubuğunda x noktasına, h kadar (ekran oranı) yükselerek uçar.
    fn fly_to(&mut self, i: usize, x: f64, h: f64) {
        let (x0, y0) = (self.birds[i].x, self.birds[i].y);
        let y1 = self.perch.top as f64;
        let up = y0.min(y1) - y1 * h;
        self.start_flight(i, [(x0, y0), (x0 + (x - x0) * 0.25, up), (x0 + (x - x0) * 0.75, up), (x, y1)], false);
    }
    /// Ekranda geniş bir tur atıp geri konar.
    fn loop_flight(&mut self, i: usize) {
        let x = self.free_x(i);
        let (l, r, h) = (self.perch.left as f64, self.perch.right as f64, self.perch.top as f64);
        let (x0, y0) = (self.birds[i].x, self.birds[i].y);
        let side = if x0 > (l + r) / 2.0 { l } else { r };
        let c1 = (side * 0.7 + x0 * 0.3, h * self.rng.range(-0.25, 0.3));
        let c2 = (x + (x - side) * 0.3, h * self.rng.range(-0.1, 0.35));
        self.start_flight(i, [(x0, y0), c1, c2, (x, h)], false);
    }
    fn fly_away(&mut self, i: usize) {
        let (x0, y0) = (self.birds[i].x, self.birds[i].y);
        let m = 260.0 * self.sprites.scale;
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) } as f64;
        let x1 = if (i == 0) == (self.rng.f() < 0.8) { -m } else { sw + m };
        let y1 = self.perch.top as f64 * self.rng.range(0.1, 0.4);
        self.start_flight(i, [(x0, y0), (x0 + (x1 - x0) * 0.2, y0 * 0.6), (x0 + (x1 - x0) * 0.6, y1), (x1, y1)], true);
    }
    fn talk(&mut self, i: usize, secs: f64) {
        self.pose_for(i, Pose::Talk, secs);
    }
    fn pose_for(&mut self, i: usize, p: Pose, secs: f64) {
        let b = &mut self.birds[i];
        if b.flight.is_none() && !b.away {
            b.walk_to = None;
            b.pose = p;
            b.pose_until = Some(Instant::now() + Duration::from_secs_f64(secs));
        }
    }
    fn schedule(&mut self, i: usize) {
        let (a, b) = [(150.0, 420.0), (45.0, 140.0), (15.0, 50.0)][self.data.settings.flights.min(2) as usize];
        self.birds[i].next_act = Instant::now() + Duration::from_secs_f64(self.rng.range(a, b));
    }
    fn idle_act(&mut self, i: usize) {
        self.schedule(i);
        match (self.rng.f() * 100.0) as u32 {
            0..=34 => self.loop_flight(i),
            35..=49 => {
                self.fly_away(i);
                let s = self.rng.range(15.0, 45.0);
                self.birds[i].back_at = Some(Instant::now() + Duration::from_secs_f64(s));
            }
            50..=74 => {
                let d = self.rng.range(60.0, 170.0) * self.sprites.scale * if self.rng.f() < 0.5 { -1.0 } else { 1.0 };
                let x = self.clamp_x(self.birds[i].x + d);
                if (x - self.birds[1 - i].x).abs() > 170.0 * self.sprites.scale {
                    self.birds[i].walk_to = Some(x);
                }
            }
            _ => {
                let s = self.rng.range(1.5, 3.5);
                self.pose_for(i, Pose::Preen, s)
            }
        }
    }

    // ---- konuşma ----

    /// Tek kuş konuşur, ötekinin balonu kapanır.
    fn say(&mut self, bird: usize, text: String, buttons: Vec<(&'static str, Act)>, secs: u64, pose: Pose) {
        self.close_bubble(1 - bird);
        self.speak(bird, text, buttons, secs, pose);
    }
    fn speak(&mut self, bird: usize, text: String, buttons: Vec<(&'static str, Act)>, secs: u64, pose: Pose) {
        if self.birds[bird].away || self.birds[bird].flight.is_some() {
            if self.birds[bird].away {
                let x = self.free_x(bird);
                self.fly_to(bird, x, 0.1);
            }
            self.pending[bird] = Some(Pending { text, buttons, secs, pose });
            return;
        }
        self.pose_for(bird, pose, if pose == Pose::Scroll { secs as f64 } else { 1.8 });
        self.bubbles[bird] = Some(Bubble { bird, text, buttons, hits: vec![], until: Instant::now() + Duration::from_secs(secs), size: (0, 0) });
        self.draw_bubbles();
    }
    /// Konuşan ya da konuşmak için konmayı bekleyen kuş var mı
    fn talking(&self) -> bool {
        self.bubbles.iter().any(Option::is_some) || self.pending.iter().any(Option::is_some)
    }
    fn hush(&mut self) {
        self.pending = [None, None];
        (0..2).for_each(|i| self.close_bubble(i));
    }
    fn close_bubble(&mut self, i: usize) {
        if let Some(b) = self.bubbles[i].take() {
            self.bubble_layers[i].show(false);
            if self.birds[b.bird].pose == Pose::Scroll {
                self.birds[b.bird].pose_until = Some(Instant::now());
            }
            self.schedule(b.bird);
        }
    }

    /// Balonların sol kenarları; iki kuş birlikte konuşurken üst üste binmezler.
    fn bubble_lefts(&self) -> [i32; 2] {
        let sw = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let both = self.bubbles.iter().all(Option::is_some);
        bubble_lefts([self.birds[0].x as i32, self.birds[1].x as i32], both, BUBBLE_W * art(self.dpi), sw, (8.0 * self.dpi) as i32)
    }
    fn draw_bubbles(&mut self) {
        let left = self.bubble_lefts();
        for i in 0..2 {
            let Some(b) = &mut self.bubbles[i] else { continue };
            paint_bubble(&mut self.bubble_layers[i], b, self.birds[i].x as i32 - left[i], self.dpi);
        }
        self.place_bubbles(true);
        for l in self.bubbles.iter().zip(&self.bubble_layers).filter(|b| b.0.is_some()) {
            l.1.show(!self.hidden);
            l.1.raise();
        }
    }
    fn place_bubbles(&self, redraw: bool) {
        let left = self.bubble_lefts();
        for (i, b) in self.bubbles.iter().enumerate() {
            let Some(b) = b else { continue };
            let gap = (8.0 * self.dpi) as i32;
            let y = ((self.birds[i].y - (FEET_Y - HEAD_Y + 12.0) * self.sprites.scale) as i32 - b.size.1).max(gap);
            if redraw {
                self.bubble_layers[i].present(left[i], y);
            } else {
                self.bubble_layers[i].move_to(left[i], y);
            }
        }
    }

    /// Söylenmemiş kazanç, övgü ve cezaları söz sırasına koyar.
    fn news(&mut self) {
        let d = &self.data;
        if d.told.is_empty() && !d.praise && d.lost == 0 {
            return;
        }
        let (told, praise, lost) = (d.told.clone(), d.praise, d.lost);
        self.save(|d| {
            d.told.clear();
            (d.praise, d.lost) = (false, 0);
        });
        let n = (self.rng.f() * 3.0) as usize;
        self.script.extend(news_steps(&told, praise, lost, n));
    }
    /// Zamanlayıcı çaldı: ses hemen çıkar, iki kuş da konuşur.
    fn ring(&mut self, r: Ring, work: i64, rest: i64) {
        self.play(&[0, 1]);
        self.hush();
        if self.hidden {
            self.script.clear();
        }
        let [h, m] = data::ring_text(r, work, rest);
        let mut buttons = vec![];
        if self.data.timer.is_some() {
            if r == Ring::RestOver {
                buttons.push((tr("Ara ver", "Pause"), Act::Pause));
            }
            buttons.push((tr("Bitir", "End"), Act::StopTimer));
        }
        self.script.push_front(Step { lines: vec![(0, h), (1, m)], buttons, secs: 30, caw: false });
    }

    // ---- zaman ----

    /// Saniyelik işler: hatırlatma, odak, tam ekran, uyku.
    fn slow(&mut self, now: Instant) {
        self.slow_n = self.slow_n.wrapping_add(1);
        let t = data::now();
        // Saat bir anda atladıysa bilgisayar uykudan uyanmıştır.
        if (t - self.last_slow).num_seconds() > 120 {
            self.oath = true;
            self.greet_at = now + Duration::from_secs(4);
        }
        self.last_slow = t;
        // Zamanlayıcı tam ekranda da çalar; balon ekran boşalınca görünür.
        if self.data.timer_due(t) {
            let was = self.data.timer.clone();
            let mut rang = None;
            self.save(|d| rang = d.step_timer(t));
            if let (Some(r), Some(w)) = (rang, was) {
                self.ring(r, w.work, w.rest);
            }
        }
        if self.data.unsettled(t) {
            self.save(|d| {
                d.settle(t);
            });
        }
        let full = fullscreen();
        if full != self.hidden {
            self.hidden = full;
            self.birds.iter().for_each(|b| {
                b.glow.show(!full);
                b.layer.show(!full);
            });
            for (l, b) in self.bubble_layers.iter().zip(&self.bubbles) {
                l.show(!full && b.is_some());
            }
        }
        if full {
            return;
        }
        if self.slow_n % 5 == 0 {
            let p = perch_area();
            if (p.top, p.right) != (self.perch.top, self.perch.right) {
                self.relocate();
            }
            self.birds.iter().for_each(|b| b.glow.raise());
            self.birds.iter().for_each(|b| b.layer.raise());
            self.bubbles.iter().zip(&self.bubble_layers).filter(|b| b.0.is_some()).for_each(|b| b.1.raise());
        }
        for c in &mut self.panels {
            if c.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None))) {
                *c = None;
            }
        }
        // Odaklanma: kuşlar gider, süre dolunca döner.
        let focus = self.data.focus_active(t);
        if focus && !self.focusing {
            self.focusing = true;
            self.hush();
            (0..2).for_each(|i| if !self.birds[i].away { self.fly_away(i) });
        } else if !focus && self.focusing {
            self.focusing = false;
            self.arriving = false;
            let finished = self.data.focus_until.is_some();
            self.save(|d| d.focus_until = None);
            for i in 0..2 {
                let x = self.free_x(i);
                self.fly_to(i, x, 0.1);
            }
            if finished {
                self.caw(0);
                self.say(0, tr("Süre doldu. Biraz ara ver.", "Time is up. Take a short break.").into(), vec![], 8, Pose::Talk);
            }
        }
        if self.focusing {
            return;
        }
        let idle = idle_secs();
        let sleepy = idle > 300 && !self.talking() && self.script.is_empty();
        if self.asleep && !sleepy {
            self.asleep = false;
            for b in &mut self.birds {
                if b.pose == Pose::Sleep {
                    b.pose = Pose::Perch;
                }
            }
        }
        self.asleep = sleepy;
        if sleepy {
            for b in &mut self.birds {
                if b.pose == Pose::Perch && !b.away {
                    b.walk_to = None;
                    b.pose = Pose::Sleep;
                }
            }
        }
        if self.talking() {
            return;
        }
        self.news();
        if let Some(s) = self.script.pop_front() {
            if s.caw {
                self.play(&[0, 1]);
            }
            let mut buttons = Some(s.buttons);
            for (i, text) in s.lines {
                let b = if i == 0 { buttons.take().unwrap_or_default() } else { vec![] };
                self.speak(i, text, b, s.secs, Pose::Talk);
            }
            return;
        }
        if let Some((id, who)) = self.data.next_alert(t) {
            self.save(|d| d.mark_alert(id, who, t));
            let Some(task) = self.data.tasks.iter().find(|x| x.id == id).cloned() else { return };
            let buttons = vec![(tr("Başladım", "On it"), Act::Started(id)), (tr("Bitti", "Done"), Act::Done(id)), (tr("10 dk ertele", "Snooze 10 min"), Act::Snooze(id))];
            let i = who as usize;
            let (text, secs) = match who {
                Who::Huginn => (data::huginn_text(&task), data::NUDGE_AFTER_MIN as u64 * 60),
                Who::Muninn => (data::muninn_text(&task), 600),
            };
            // Dikkat çeksin: önce tur atar, konunca söyler.
            self.caw(i);
            self.birds[i].pose = Pose::Perch;
            self.loop_flight(i);
            self.pending[i] = Some(Pending { text, buttons, secs, pose: if i == 1 { Pose::Scroll } else { Pose::Talk } });
        } else if now >= self.greet_at && idle < 60 && self.data.introduced < 2 {
            // İlk gelişte sırayla kendilerini tanıtırlar; hikâye okunuyorsa beklerler.
            let i = self.data.introduced as usize;
            let reading = !self.data.story_seen && self.panels[2].is_some();
            if reading || self.birds[i].away || self.birds[i].flight.is_some() {
                return;
            }
            self.save(|d| d.introduced = i as u8 + 1);
            if self.start.elapsed().as_secs() > 8 {
                self.caw(i);
            }
            self.say(i, data::intro(i).into(), vec![(tr("Memnun oldum", "Nice to meet you"), Act::Close)], 60, [Pose::Talk, Pose::Scroll][i]);
        } else if now >= self.greet_at && idle < 60 && self.oath {
            self.oath = false;
            self.say(0, data::oath().into(), vec![], 9, Pose::Talk);
        } else if now >= self.greet_at && idle < 60 && self.data.last_greet != Some(t.date()) {
            self.save(|d| d.last_greet = Some(t.date()));
            if let Some(g) = self.data.greeting(t.date()) {
                // Açılışta zaten gakladı, hemen ardından bir daha ötmesin.
                if self.start.elapsed().as_secs() > 15 {
                    self.caw(1);
                }
                self.say(1, g, vec![], 15, Pose::Scroll);
            }
        }
    }

    /// Bir adım ilerletir, sonraki uyanmaya kadar beklenecek süreyi (ms) döner.
    fn tick(&mut self, now: Instant) -> u32 {
        if now >= self.next_slow {
            self.next_slow = now + Duration::from_secs(1);
            self.slow(now);
        }
        for i in 0..2 {
            if self.bubbles[i].as_ref().is_some_and(|b| now >= b.until) {
                self.close_bubble(i);
            }
        }
        let mut wait = self.next_slow.saturating_duration_since(now).as_millis() as u32;
        if self.hidden {
            return wait.max(1);
        }
        for i in 0..2 {
            let dragging = self.drag.is_some_and(|d| d.0 == i && d.2);
            let busy = self.bubbles[i].is_some() || self.pending[1 - i].is_some() || self.panels[i].is_some();
            let mut landed = false;
            let perch_y = self.perch.top as f64;
            let step = 60.0 * self.sprites.scale;
            let b = &mut self.birds[i];
            if let Some(f) = &b.flight {
                let p = (now.duration_since(f.t0).as_secs_f64() / f.secs).min(1.0);
                // Kalkış ve inişte yavaş, arada sabit hız.
                let q = p + (p * p * (3.0 - 2.0 * p) - p) * 0.75;
                let (a, r) = (1.0 - q, q);
                let k = [a * a * a, 3.0 * a * a * r, 3.0 * a * r * r, r * r * r];
                let x = (0..4).map(|j| k[j] * f.p[j].0).sum::<f64>();
                b.y = (0..4).map(|j| k[j] * f.p[j].1).sum();
                if (x - b.x).abs() > 0.6 {
                    b.flip = x < b.x;
                }
                b.x = x;
                if p >= 1.0 {
                    b.away = f.away;
                    b.flight = None;
                    b.pose = Pose::Perch;
                    landed = !b.away;
                }
            } else if let Some(t) = b.walk_to {
                let d = t - b.x;
                b.flip = d < 0.0;
                b.pose = Pose::Walk;
                b.x += d.signum() * (step * 0.033).min(d.abs());
                if d.abs() < 1.0 {
                    b.walk_to = None;
                    b.pose = Pose::Perch;
                }
            } else if !dragging && !b.away {
                b.y = perch_y;
                if b.pose_until.is_some_and(|t| now >= t) {
                    b.pose_until = None;
                    b.pose = Pose::Perch;
                }
            }
            if landed {
                self.schedule(i);
                if let Some(p) = self.pending[i].take() {
                    self.speak(i, p.text, p.buttons, p.secs, p.pose);
                }
            }
            let b = &self.birds[i];
            if b.away && !self.focusing && b.back_at.is_some_and(|t| now >= t) {
                if std::mem::take(&mut self.arriving) {
                    self.play(&[0, 1]);
                }
                let x = self.free_x(i);
                self.fly_to(i, x, 0.1);
            } else if b.pose == Pose::Perch && !b.away && !dragging && !busy && !self.asleep && b.walk_to.is_none() && b.flight.is_none() && now >= b.next_act {
                self.idle_act(i);
            }
            let b = &self.birds[i];
            wait = wait.min(match b.pose {
                _ if b.away => 1000,
                Pose::Fly => 15,
                Pose::Walk => 33,
                Pose::Talk => 65,
                Pose::Perch => 150,
                _ => 300,
            });
            self.draw_bird(i, now);
            if self.draw_glow(i, now, wait) {
                wait = wait.min(33);
            }
        }
        if self.talking() && (self.drag.is_some() || self.birds.iter().any(|b| b.walk_to.is_some())) {
            self.place_bubbles(false);
        }
        wait.max(1)
    }

    /// Konunca ışık yavaşça yanar, kalkınca söner. Değişim sürüyorsa true döner.
    fn draw_glow(&mut self, i: usize, now: Instant, step_ms: u32) -> bool {
        let s = &self.sprites;
        let b = &mut self.birds[i];
        let seated = b.flight.is_none() && !b.away && !matches!(b.pose, Pose::Fly | Pose::Walk);
        let step = step_ms.min(33) as f64 / 1000.0;
        b.glow_level = if seated { (b.glow_level + step / 0.9).min(1.0) } else { (b.glow_level - step / 0.35).max(0.0) };
        let pad = (42.0 * s.scale).round() as usize;
        if seated {
            // Konuşma ve nefes kareleri aynı ışığı kullanır.
            let f = match b.pose {
                Pose::Sleep | Pose::Preen | Pose::Scroll => frame(b.pose, 0),
                _ => 0,
            };
            if b.glow_shape != (f, b.flip) {
                b.glow.resize((s.w + 2 * pad) as i32, (s.h + 2 * pad) as i32);
                halo(&s.frames[i * FRAMES + f], (s.w, s.h), pad, b.flip, COLORS[i], b.glow.pixels());
                b.glow_shape = (f, b.flip);
                b.glow_shown.2 = 1;
            }
        }
        // Çok hafif, yavaş bir soluma.
        let t = now.duration_since(self.start).as_secs_f64() + i as f64 * 2.0;
        let alpha = (b.glow_level * (215.0 + 40.0 * (t * std::f64::consts::TAU / 5.0).sin())) as u8 & !3;
        let shown = (b.pos.0 - pad as i32, b.pos.1 - pad as i32, alpha);
        if shown != b.glow_shown && (alpha > 0 || b.glow_shown.2 > 0) {
            b.glow.present_alpha(shown.0, shown.1, alpha);
            b.glow_shown = shown;
        }
        if seated { b.glow_level < 1.0 } else { b.glow_level > 0.0 }
    }

    fn draw_bird(&mut self, i: usize, now: Instant) {
        let s = &self.sprites;
        let b = &mut self.birds[i];
        let ms = now.duration_since(self.start).as_millis() + i as u128 * 1700;
        let shown = (frame(b.pose, ms), b.flip);
        let pos = ((b.x - s.w as f64 / 2.0).round() as i32, (b.y - FEET_Y * s.scale).round() as i32);
        if shown != b.shown {
            let src = &s.frames[i * FRAMES + shown.0];
            let dst = b.layer.pixels();
            if shown.1 {
                for (d, r) in dst.chunks_exact_mut(s.w).zip(src.chunks_exact(s.w)) {
                    d.iter_mut().zip(r.iter().rev()).for_each(|(d, s)| *d = *s);
                }
            } else {
                dst.copy_from_slice(src);
            }
            b.layer.present(pos.0, pos.1);
        } else if pos != b.pos {
            b.layer.move_to(pos.0, pos.1);
        }
        (b.shown, b.pos) = (shown, pos);
    }
}

/// Balon eni (sanat pikseli)
const BUBBLE_W: i32 = 176;
/// Bir sanat pikseli; arayüzdekiyle aynı boy.
fn art(dpi: f64) -> i32 {
    (1.6 * dpi).round().max(1.0) as i32
}
/// Her balon kuşunun üstünde ortalanır; ikisi çakışırsa eşit açılırlar.
fn bubble_lefts(birds: [i32; 2], both: bool, w: i32, screen: i32, gap: i32) -> [i32; 2] {
    let max = (screen - w - gap).max(gap);
    let mut x = birds.map(|b| (b - w / 2).clamp(gap, max));
    if both {
        let l = if birds[0] <= birds[1] { 0 } else { 1 };
        let over = x[l] + w + gap - x[1 - l];
        if over > 0 {
            x[l] = (x[l] - over / 2).clamp(gap, (max - w - gap).max(gap));
            x[1 - l] = (x[l] + w + gap).min(max);
        }
    }
    x
}
/// Kazanç, günün ilk işi, geç biten ve hiç yapılmayan işler için sözler.
fn news_steps(told: &[i64], praise: bool, lost: i64, doubt: usize) -> Vec<Step> {
    let one = |i: usize, t: String, secs: u64| Step { lines: vec![(i, t)], buttons: vec![], secs, caw: false };
    let mut v = vec![];
    let won: i64 = told.iter().sum();
    if won > 0 {
        v.push(Step { lines: vec![(0, data::won(won)), (1, data::won(won))], buttons: vec![], secs: 6, caw: true });
        if praise {
            v.push(one(0, data::praise().into(), 6));
            v.push(one(1, data::doubt(doubt).into(), 9));
        }
    }
    if told.contains(&0) {
        v.push(one(1, data::too_late().into(), 8));
    }
    if lost > 0 {
        v.push(one(1, data::lost(lost), 12));
    }
    v
}

/// Piksel konuşma balonu: Huginn'inki taş levha, Muninn'inki parşömen.
/// `tail`: kuşun balonun sol kenarına uzaklığı.
fn paint_bubble(l: &mut Layer, b: &mut Bubble, tail_x: i32, dpi: f64) {
        let k = art(dpi);
        let bgr = |c: u32| (c & 0xff) << 16 | (c & 0xff00) | c >> 16;
        // [gövde, ışık, gölge, dış çizgi, ad, yazı, düğme, düğme ışık, düğme gölge, ilk düğme, ışığı, gölgesi, ilk düğme yazısı, düğme yazısı]
        let c: [u32; 14] = if b.bird == 0 {
            [0x16242f, 0x3a5965, 0x0d1820, 0x05070b, 0x4fd8d2, 0xdcefef, 0x24394a, 0x46697a, 0x0d1820, 0x4fd8d2, 0xb4fff4, 0x1f7f84, 0x05070b, 0xdcefef]
        } else {
            [0xdcc39a, 0xf5e6c3, 0x9c7a50, 0x2a170d, 0x5b2f9e, 0x3b2416, 0xc4a475, 0xf5e6c3, 0x8a6238, 0x7a45c8, 0xb98aff, 0x43207a, 0xffffff, 0x3b2416]
        };
        const CLEAR: u32 = 0xff00ff;
        unsafe {
            static FONT: std::sync::Once = std::sync::Once::new();
            FONT.call_once(|| {
                let f = include_bytes!("../assets/kuzgun-pixel.ttf");
                let n = 0u32;
                let h = AddFontMemResourceEx(f.as_ptr() as _, f.len() as u32, std::ptr::null_mut(), &n);
                debug_assert!(!h.is_null() && n > 0, "piksel yazı tipi yüklenmedi");
            });
            let font = CreateFontW(-11 * k, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET as _, 0, 0, NONANTIALIASED_QUALITY as _, 0, wide("Kuzgun Pixel").as_ptr());
            let (pad, w, tail) = (9 * k, BUBBLE_W * k, 6 * k);
            let text = wide(&b.text);
            let old = SelectObject(l.dc(), font as _);
            let mut r = RECT { left: 0, top: 0, right: w - 2 * pad, bottom: 0 };
            DrawTextW(l.dc(), text.as_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
            let (name_h, btn_h, text_h) = (14 * k, 17 * k, r.bottom);
            let body = pad + name_h + text_h + if b.buttons.is_empty() { 0 } else { 7 * k + btn_h } + pad;
            let h = body + tail;
            l.resize(w, h);
            let dc = l.dc();
            let fill = |x: i32, y: i32, w: i32, h: i32, c: u32| {
                let br = CreateSolidBrush(bgr(c));
                FillRect(dc, &RECT { left: x, top: y, right: x + w, bottom: y + h }, br);
                DeleteObject(br as _);
            };
            let slab = |x: i32, y: i32, w: i32, h: i32, [body, hi, lo, edge]: [u32; 4]| {
                fill(x + k, y, w - 2 * k, h, edge);
                fill(x, y + k, w, h - 2 * k, edge);
                fill(x + k, y + k, w - 2 * k, h - 2 * k, body);
                fill(x + k, y + k, w - 2 * k, k, hi);
                fill(x + k, y + k, k, h - 2 * k, hi);
                fill(x + k, y + h - 2 * k, w - 2 * k, k, lo);
                fill(x + w - 2 * k, y + k, k, h - 2 * k, lo);
            };
            fill(0, 0, w, h, CLEAR);
            slab(0, 0, w, body, [c[0], c[1], c[2], c[3]]);
            // Kuşa inen basamaklı kuyruk
            let mid = tail_x.clamp(14 * k, w - 14 * k);
            for n in 0..6 {
                let half = (6 - n) * k;
                fill(mid - half, body - 2 * k + n * k, 2 * half, 2 * k, c[3]);
            }
            for n in 0..5 {
                let half = (5 - n) * k;
                fill(mid - half, body - 2 * k + n * k, 2 * half, k, c[0]);
            }
            SetBkMode(dc, TRANSPARENT as _);
            SetTextColor(dc, bgr(c[4]));
            let mut nr = RECT { left: pad, top: 7 * k, right: w - pad, bottom: 7 * k + name_h };
            DrawTextW(dc, wide(NAMES[b.bird]).as_ptr(), -1, &mut nr, DT_SINGLELINE | DT_NOPREFIX);
            let mut s = SIZE { cx: 0, cy: 0 };
            let name = wide(NAMES[b.bird]);
            GetTextExtentPoint32W(dc, name.as_ptr(), name.len() as i32 - 1, &mut s);
            let mut x = pad + s.cx + 3 * k;
            while x + 3 * k <= w - pad {
                fill(x, 13 * k, if b.bird == 0 { 3 * k } else { k }, k, if b.bird == 0 { c[1] } else { c[2] });
                x += if b.bird == 0 { 5 * k } else { 3 * k };
            }
            SetTextColor(dc, bgr(c[5]));
            let mut tr = RECT { left: pad, top: pad + name_h, right: w - pad, bottom: pad + name_h + text_h };
            DrawTextW(dc, text.as_ptr(), -1, &mut tr, DT_WORDBREAK | DT_NOPREFIX);
            b.hits.clear();
            let mut x = pad;
            for (n, (label, act)) in b.buttons.iter().enumerate() {
                let t = wide(label);
                GetTextExtentPoint32W(dc, t.as_ptr(), t.len() as i32 - 1, &mut s);
                let r = RECT { left: x, top: body - pad - btn_h, right: x + s.cx + 11 * k, bottom: body - pad };
                let q = if n == 0 { [c[9], c[10], c[11], c[3]] } else { [c[6], c[7], c[8], c[3]] };
                slab(r.left, r.top, r.right - r.left, btn_h, q);
                SetTextColor(dc, bgr(if n == 0 { c[12] } else { c[13] }));
                let mut tr = RECT { left: x + 6 * k, top: r.top + 3 * k, right: r.right, bottom: r.bottom };
                DrawTextW(dc, t.as_ptr(), -1, &mut tr, DT_SINGLELINE | DT_NOPREFIX);
                b.hits.push((r, *act));
                x = r.right + 4 * k;
            }
            SelectObject(dc, old);
            DeleteObject(font as _);
            // GDI alfa yazmaz: boş kalan yerler saydam, gerisi dolu.
            for p in l.pixels().iter_mut() {
                *p = if *p & 0xffffff == CLEAR { 0 } else { *p | 0xff00_0000 };
            }
            b.size = (w, h);
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balonlar_cakismaz() {
        for (a, b) in [(900, 950), (950, 900), (60, 90), (1890, 1850), (300, 1500)] {
            let x = bubble_lefts([a, b], true, 352, 1920, 10);
            assert!((x[0] - x[1]).abs() >= 362, "{a} {b} {x:?}");
            assert!(x.iter().all(|x| (10..=1920 - 362).contains(x)), "{a} {b} {x:?}");
            assert_eq!(a <= b, x[0] < x[1]);
        }
        assert_eq!(bubble_lefts([900, 950], false, 352, 1920, 10), [724, 774]);
    }
    #[test]
    fn haberler() {
        let _g = data::TEST_LOCK.lock().unwrap();
        data::set_lang(0);
        let who = |v: &[Step]| v.iter().map(|s| s.lines.iter().map(|l| l.0).collect::<Vec<_>>()).collect::<Vec<_>>();
        let v = news_steps(&[30, 20], true, 0, 0);
        assert_eq!(who(&v), [vec![0, 1], vec![0], vec![1]]);
        assert!(v[0].lines.iter().all(|l| l.1 == "50 ODİN PUANI KAZANDIN!"));
        assert_eq!(who(&news_steps(&[20], false, 0, 1)), [vec![0, 1]]);
        assert_eq!(who(&news_steps(&[0], false, 2, 1)), [vec![1], vec![1]]);
    }

    /// Balonu ekrana çıkarmadan çizer; `HUGINN_RESIM` verilirse resmini kaydeder.
    #[test]
    fn balon_cizimi() {
        for (lang, bird, won) in [(0, 0, 0), (0, 1, 0), (1, 0, 0), (1, 1, 0), (0, 0, 30), (0, 1, 30)] {
            data::set_lang(lang);
            let mut l = Layer::new(90 + bird as isize);
            let buttons = vec![(tr("Başladım", "On it"), Act::Close), (tr("Bitti", "Done"), Act::Close), (tr("10 dk ertele", "Snooze 10 min"), Act::Close)];
            let text = if won > 0 { data::won(won) } else { data::intro(bird).to_string() };
            let mut b = Bubble { bird, text, buttons, hits: vec![], until: Instant::now(), size: (0, 0) };
            paint_bubble(&mut l, &mut b, 176, 1.25);
            assert_eq!(b.hits.len(), 3);
            assert!(b.hits.iter().all(|(r, _)| r.right <= b.size.0 && r.bottom <= b.size.1), "düğme balondan taşıyor");
            let px: Vec<u8> = l.pixels().iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, (p >> 24) as u8]).collect();
            assert!(px[3] == 0 && px.chunks(4).any(|p| p[3] == 255));
            if let Ok(dir) = std::env::var("HUGINN_RESIM") {
                let f = std::fs::File::create(format!("{dir}/balon{bird}{lang}{won}.png")).unwrap();
                let mut e = png::Encoder::new(f, b.size.0 as u32, b.size.1 as u32);
                e.set_color(png::ColorType::Rgba);
                e.write_header().unwrap().write_image_data(&px).unwrap();
            }
        }
    }
}
