//! Görevler, notlar ve ayarlar. Kuşlar ile arayüz ayrı süreçler olduğu için
//! her değişiklik kilit altında dosyadan okunup geri yazılır.

use crate::win::{wide, NamedLock};
use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

thread_local! {
    static LANG: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}
/// Seçili dile göre metin. Dil, kayıt dosyası her okunduğunda ayarlardan güncellenir.
pub fn tr(turkish: &'static str, english: &'static str) -> &'static str {
    if en() { english } else { turkish }
}
pub fn en() -> bool {
    LANG.get() == 1
}
#[cfg(test)]
pub fn set_lang(l: u8) {
    LANG.set(l);
}
/// Dil hiç seçilmediyse Windows'un diline uyar: Türkçe değilse İngilizce.
fn system_lang() -> u8 {
    if cfg!(test) {
        return 0;
    }
    const TURKISH: u16 = 0x1f;
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    (id & 0x3ff != TURKISH) as u8
}
/// Saat yazımı: 14.30 ya da 14:30
pub fn clock(t: NaiveTime) -> String {
    t.format(tr("%H.%M", "%H:%M")).to_string()
}

/// Huginn'den sonra Muninn'in araya girmesi için geçen süre.
pub const NUDGE_AFTER_MIN: i64 = 3;
pub const SNOOZE_MIN: i64 = 10;
pub const FOCUS_MIN: i64 = 25;
/// Bundan eski görevler tek tek çalmaz, sabah özetinde söylenir.
const STALE_HOURS: i64 = 12;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Task {
    pub id: u64,
    pub title: String,
    pub date: NaiveDate,
    /// İlk söz verilen gün; kaç gündür ertelendiğini bulmak için.
    pub first_date: NaiveDate,
    pub time: Option<NaiveTime>,
    pub created: NaiveDateTime,
    #[serde(default)]
    pub done: Option<NaiveDateTime>,
    #[serde(default)]
    pub postponed: u32,
    #[serde(default)]
    pub snooze: Option<NaiveDateTime>,
    /// 0: haber verilmedi, 1: Huginn söyledi, 2: Muninn söyledi, 3: kullanıcı başladı
    #[serde(default)]
    pub stage: u8,
    #[serde(default)]
    pub nudged: Option<NaiveDateTime>,
    /// Elle verilen sıra; hiç sürüklenmediyse `UNSORTED`, o zaman saate göre dizilir.
    #[serde(default = "unsorted")]
    pub order: u32,
    /// Zamanında biterse kazandıracağı Odin puanı
    #[serde(default = "min_points")]
    pub points: u8,
    /// Bitince verilen puan; geri alınırsa aynısı düşülür.
    #[serde(default)]
    pub earned: Option<i64>,
    /// Günü bitmeden geçti: ceza kesildi, artık puan getirmez.
    #[serde(default)]
    pub missed: bool,
}
pub const POINTS: std::ops::RangeInclusive<u8> = 10..=50;
/// Günü geçen her iş bir kez bu kadar götürür.
pub const PENALTY: i64 = 10;
fn min_points() -> u8 {
    *POINTS.start()
}
pub const UNSORTED: u32 = u32::MAX;
fn unsorted() -> u32 {
    UNSORTED
}

impl Task {
    pub fn due(&self) -> Option<NaiveDateTime> {
        self.snooze.or(self.time.map(|t| self.date.and_time(t)))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u64,
    pub text: String,
    pub created: NaiveDateTime,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub sound: bool,
    pub volume: f32,
    /// 0 küçük, 1 orta, 2 büyük
    pub size: u8,
    /// 0 az, 1 normal, 2 çok
    pub flights: u8,
    /// 0 Türkçe, 1 İngilizce
    pub lang: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self { sound: true, volume: 0.6, size: 1, flights: 1, lang: system_lang() }
    }
}

/// Çalışma ve mola döngüsü. Süreler dakika; mola 0 ise tek çalışma.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Timer {
    pub work: i64,
    pub rest: i64,
    pub resting: bool,
    pub until: NaiveDateTime,
    /// Ara verildiyse kalan saniye
    #[serde(default)]
    pub paused: Option<i64>,
}
impl Timer {
    pub fn left(&self, now: NaiveDateTime) -> i64 {
        self.paused.unwrap_or_else(|| (self.until - now).num_seconds().max(0))
    }
}
pub const WORKS: [i64; 5] = [15, 30, 60, 90, 120];
pub const RESTS: [i64; 5] = [0, 5, 10, 15, 30];
/// Bilgisayar uyurken kaçan süre için döngü kendi kendine sürmesin.
const TIMER_STALE_MIN: i64 = 10;
/// Zamanlayıcının çaldığı an.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Ring {
    WorkOver,
    RestOver,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Data {
    pub next_id: u64,
    pub tasks: Vec<Task>,
    pub notes: Vec<Note>,
    pub settings: Settings,
    pub last_greet: Option<NaiveDate>,
    pub focus_until: Option<NaiveDateTime>,
    /// Açılıştaki hikâye parşömeni okundu mu
    pub story_seen: bool,
    /// Kendini tanıtan kuş sayısı: önce Huginn, sonra Muninn
    pub introduced: u8,
    /// Odin puanı; eksiye düşebilir.
    pub score: i64,
    /// Puan sistemi başladı mı; ondan önce gecikmiş işlere ceza yazılmaz.
    pub scoring: bool,
    /// Kuşların henüz söylemediği kazançlar; 0 geç bitmiş iş demek.
    pub told: Vec<i64>,
    /// Muninn'in henüz söylemediği, günü geçmiş iş sayısı
    pub lost: i64,
    /// Günün ilk işinin övüldüğü son gün ve övgünün söylenmeyi bekleyip beklemediği
    pub praised: Option<NaiveDate>,
    pub praise: bool,
    pub timer: Option<Timer>,
    /// Son seçilen çalışma ve mola süresi
    pub timer_last: Option<(i64, i64)>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Who {
    Huginn,
    Muninn,
}

impl Data {
    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
    pub fn add_task(&mut self, title: &str, date: NaiveDate, time: Option<NaiveTime>, now: NaiveDateTime) -> u64 {
        let id = self.new_id();
        // Saati geçmiş bir görev eklenirse hemen çalmasın.
        let past = time.is_some_and(|t| date.and_time(t) <= now);
        self.tasks.push(Task {
            id,
            title: title.trim().into(),
            date,
            first_date: date,
            time,
            created: now,
            done: None,
            postponed: 0,
            snooze: None,
            stage: if past { 3 } else { 0 },
            nudged: None,
            order: UNSORTED,
            points: min_points(),
            earned: None,
            missed: false,
        });
        id
    }
    pub fn add_note(&mut self, text: &str, now: NaiveDateTime) {
        let id = self.new_id();
        self.notes.push(Note { id, text: text.trim().into(), created: now });
    }
    pub fn task_mut(&mut self, id: u64) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }
    pub fn set_done(&mut self, id: u64, done: bool, now: NaiveDateTime) {
        self.settle(now);
        let Some(t) = self.task_mut(id) else { return };
        if t.done.is_some() == done {
            return;
        }
        t.done = done.then_some(now);
        if !done {
            if let Some(e) = t.earned.take() {
                self.score -= e;
                if let Some(i) = self.told.iter().position(|x| *x == e) {
                    self.told.remove(i);
                }
            }
            return;
        }
        let e = if t.missed { 0 } else { t.points as i64 };
        if !t.missed {
            t.earned = Some(e);
        }
        self.score += e;
        self.told.push(e);
        if e > 0 && self.praised != Some(now.date()) {
            self.praised = Some(now.date());
            self.praise = true;
        }
    }
    pub fn set_points(&mut self, id: u64, points: u8) {
        if let Some(t) = self.task_mut(id) {
            t.points = points.clamp(*POINTS.start(), *POINTS.end());
        }
    }
    /// Günü geçmiş ve cezası kesilmemiş iş var mı
    pub fn unsettled(&self, now: NaiveDateTime) -> bool {
        !self.scoring || self.tasks.iter().any(|t| t.done.is_none() && !t.missed && t.date < now.date())
    }
    /// Günü geçen işlerin cezasını bir kez keser, kaç iş olduğunu döner.
    pub fn settle(&mut self, now: NaiveDateTime) -> i64 {
        let mut n = 0;
        for t in self.tasks.iter_mut().filter(|t| t.done.is_none() && !t.missed && t.date < now.date()) {
            t.missed = true;
            n += 1;
        }
        if !std::mem::replace(&mut self.scoring, true) {
            return 0;
        }
        self.score -= n * PENALTY;
        self.lost += n;
        n
    }

    // ---- zamanlayıcı ----

    pub fn start_timer(&mut self, work: i64, rest: i64, now: NaiveDateTime) {
        self.timer_last = Some((work, rest));
        self.focus_until = None;
        self.timer = Some(Timer { work, rest, resting: false, until: now + Duration::minutes(work), paused: None });
    }
    /// Çalışıyorsa durdurur, durmuşsa kaldığı yerden sürdürür.
    pub fn toggle_timer(&mut self, now: NaiveDateTime) {
        if let Some(t) = &mut self.timer {
            match t.paused.take() {
                Some(left) => t.until = now + Duration::seconds(left),
                None => t.paused = Some(t.left(now)),
            }
        }
    }
    pub fn timer_due(&self, now: NaiveDateTime) -> bool {
        self.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.until <= now)
    }
    /// Süre dolduysa sıradaki bölüme geçer.
    pub fn step_timer(&mut self, now: NaiveDateTime) -> Option<Ring> {
        if !self.timer_due(now) {
            return None;
        }
        let t = self.timer.as_mut()?;
        if now - t.until > Duration::minutes(TIMER_STALE_MIN) {
            self.timer = None;
            return None;
        }
        if t.resting {
            t.resting = false;
            t.until = now + Duration::minutes(t.work);
            return Some(Ring::RestOver);
        }
        if t.rest == 0 {
            self.timer = None;
        } else {
            t.resting = true;
            t.until = now + Duration::minutes(t.rest);
        }
        Some(Ring::WorkOver)
    }
    pub fn snooze(&mut self, id: u64, now: NaiveDateTime) {
        if let Some(t) = self.task_mut(id) {
            t.snooze = Some(now + Duration::minutes(SNOOZE_MIN));
            t.postponed += 1;
            t.stage = 0;
            t.nudged = None;
        }
    }
    pub fn move_to(&mut self, id: u64, date: NaiveDate) {
        if let Some(t) = self.task_mut(id) {
            t.date = date;
            t.order = UNSORTED;
            t.postponed += 1;
            t.snooze = None;
            t.stage = 0;
            t.nudged = None;
        }
    }
    /// Yalnızca yazı değişirse hatırlatmaya ve ertelemeye dokunulmaz.
    pub fn edit_task(&mut self, id: u64, title: &str, date: NaiveDate, time: Option<NaiveTime>, now: NaiveDateTime) {
        self.settle(now);
        let Some(t) = self.task_mut(id) else { return };
        t.title = title.trim().into();
        if (t.date, t.time) == (date, time) {
            return;
        }
        if date != t.date {
            // Günü gelmemiş görevin gününü değiştirmek erteleme sayılmaz.
            if t.first_date > now.date() || date < t.first_date {
                t.first_date = date;
            } else if date > t.date {
                t.postponed += 1;
            }
            t.order = UNSORTED;
        }
        (t.date, t.time) = (date, time);
        t.snooze = None;
        t.nudged = None;
        t.stage = if t.due().is_some_and(|d| d <= now) { 3 } else { 0 };
    }
    pub fn edit_note(&mut self, id: u64, text: &str) {
        if let Some(n) = self.notes.iter_mut().find(|n| n.id == id) {
            n.text = text.trim().into();
        }
    }
    /// Ekranda yukarıdan aşağı görünen sırayı kaydeder.
    pub fn sort_tasks(&mut self, ids: &[u64]) {
        for (n, id) in ids.iter().enumerate() {
            if let Some(t) = self.task_mut(*id) {
                t.order = n as u32;
            }
        }
    }
    /// Notlar ekranda sondan başa durur. Aramada görünmeyen notların yeri değişmez.
    pub fn sort_notes(&mut self, ids: &[u64]) {
        let slots: Vec<usize> = (0..self.notes.len()).filter(|i| ids.contains(&self.notes[*i].id)).collect();
        let sorted: Vec<Note> = ids.iter().rev().filter_map(|id| self.notes.iter().find(|n| n.id == *id).cloned()).collect();
        for (i, n) in slots.into_iter().zip(sorted) {
            self.notes[i] = n;
        }
    }
    /// Şu an söylenmesi gereken hatırlatma: hangi görev, hangi kuş.
    pub fn next_alert(&self, now: NaiveDateTime) -> Option<(u64, Who)> {
        let open = || self.tasks.iter().filter(|t| t.done.is_none());
        let first = open()
            .filter(|t| t.stage == 0)
            .filter_map(|t| t.due().map(|d| (d, t.id)))
            .filter(|(d, _)| *d <= now && now - *d < Duration::hours(STALE_HOURS))
            .min();
        if let Some((_, id)) = first {
            return Some((id, Who::Huginn));
        }
        open()
            .find(|t| t.stage == 1 && t.nudged.is_some_and(|n| now - n >= Duration::minutes(NUDGE_AFTER_MIN)))
            .map(|t| (t.id, Who::Muninn))
    }
    pub fn mark_alert(&mut self, id: u64, who: Who, now: NaiveDateTime) {
        if let Some(t) = self.task_mut(id) {
            t.stage = if who == Who::Huginn { 1 } else { 2 };
            t.nudged = Some(now);
        }
    }
    pub fn overdue(&self, today: NaiveDate) -> Vec<&Task> {
        self.tasks.iter().filter(|t| t.done.is_none() && t.date < today).collect()
    }
    /// Günün ilk selamı; söylenecek bir şey yoksa None.
    pub fn greeting(&self, today: NaiveDate) -> Option<String> {
        let promised: Vec<&Task> = self
            .tasks
            .iter()
            .filter(|t| t.done.is_none() && t.date == today && t.created.date() < today)
            .collect();
        let late = self.overdue(today);
        let list = |v: &[&Task]| {
            let mut s = v.iter().take(3).map(|t| t.title.as_str()).collect::<Vec<_>>().join(", ");
            if v.len() > 3 {
                let n = v.len() - 3;
                s += &if en() { format!(" and {n} more") } else { format!(" ve {n} iş daha") };
            }
            s
        };
        if en() {
            let said = || format!("You said you would do this today: {}.", list(&promised));
            return match (promised.is_empty(), late.is_empty()) {
                (true, true) => None,
                (false, true) => Some(said()),
                (true, false) => Some(format!("Some things are left from earlier days: {}.", list(&late))),
                (false, false) => Some(format!("{} {} older {} still waiting too.", said(), late.len(), if late.len() == 1 { "task is" } else { "tasks are" })),
            };
        }
        match (promised.is_empty(), late.is_empty()) {
            (true, true) => None,
            (false, true) => Some(format!("Bugün şunları yapacağını söylemiştin: {}.", list(&promised))),
            (true, false) => Some(format!("Önceki günlerden kalanlar var: {}.", list(&late))),
            (false, false) => {
                Some(format!("Bugün şunları yapacağını söylemiştin: {}. Eskiden kalan {} iş de duruyor.", list(&promised), late.len()))
            }
        }
    }
    pub fn focus_active(&self, now: NaiveDateTime) -> bool {
        self.focus_until.is_some_and(|f| f > now)
    }
}

/// Kuşların ilk gelişte konuşma balonunda söyledikleri.
pub fn intro(bird: usize) -> &'static str {
    [INTRO, INTRO_EN][en() as usize][bird]
}
const INTRO_EN: [&str; 2] = [
    "I am Huginn. My name means thought. Tell me what you will do, and I will flap over when it is time. Click me to open your tasks.",
    "I am Muninn. My name means memory. I keep your notes and finished work. If you miss Huginn, I will remind you again. Click me to open my archive.",
];
const INTRO: [&str; 2] = [
    "Ben Huginn. Adım düşünce demek. Yapacaklarını bana söyle, vakti gelince kanat çırpıp haber veririm. Bana tıklarsan görevlerin açılır.",
    "Ben Muninn. Adım hafıza demek. Notlarını ve bitirdiğin işleri saklarım. Huginn'i duymazsan bir de ben hatırlatırım. Bana tıklarsan arşivim açılır.",
];

pub fn huginn_text(t: &Task) -> String {
    match t.time {
        Some(h) if t.snooze.is_none() => format!("{} {}. {}", tr("Saat", "It is"), clock(h), t.title),
        _ => format!("{} {}", tr("Yine geldim.", "Back again."), t.title),
    }
}
pub fn muninn_text(t: &Task, today: NaiveDate) -> String {
    let days = (today - t.first_date).num_days();
    if en() {
        let s = |n: i64| if n == 1 { "" } else { "s" };
        return if days > 0 {
            format!("You have put this off for {days} day{}: {}", s(days), t.title)
        } else if t.postponed > 0 {
            format!("You have put this off {} time{}: {}", t.postponed, s(t.postponed as i64), t.title)
        } else {
            format!("Huginn told you, but I think you missed it: {}", t.title)
        };
    }
    if days > 0 {
        format!("Bunu {days} gündür erteliyorsun: {}", t.title)
    } else if t.postponed > 0 {
        format!("Bunu {} kez erteledin: {}", t.postponed, t.title)
    } else {
        format!("Huginn söyledi, duymadın galiba: {}", t.title)
    }
}

pub fn oath() -> &'static str {
    tr("Görevlerini hakkıyla yap. ODİN'i hiçbir ölümlü kandıramaz.", "Do your tasks honestly. No mortal can fool ODIN.")
}
/// "1 saat 30 dakika"
pub fn span(min: i64) -> String {
    let (h, m) = (min / 60, min % 60);
    let part = |n: i64, t: &str, e: &str| match n {
        0 => String::new(),
        _ if en() => format!("{n} {e}{}", if n == 1 { "" } else { "s" }),
        _ => format!("{n} {t}"),
    };
    format!("{} {}", part(h, "saat", "hour"), part(m, "dakika", "minute")).trim().into()
}
/// Kazanç haberi: iki kuş birlikte söyler.
pub fn won(points: i64) -> String {
    if en() { format!("YOU EARNED {points} ODIN POINTS!") } else { format!("{points} ODİN PUANI KAZANDIN!") }
}
/// Günün ilk işi bitince Huginn sevinir, Muninn inanmaz.
pub fn praise() -> &'static str {
    tr("Aferin! ODİN bu habere sevinecek.", "Well done! ODIN will be glad to hear this.")
}
pub fn doubt(n: usize) -> &'static str {
    let (t, e) = [
        ("Bu kadar çabuk mu? Gerçekten yaptın mı, yoksa kutuya mı bastın? Gözüm üstünde.", "So fast? Did you really do it, or did you just tick the box? I am watching you."),
        ("Huginn hemen inanır. Ben inanmam. Bunu hafızama yazdım.", "Huginn believes anything. I do not. I have written this down."),
        ("Hmm. Öyle diyorsan öyle olsun. Ama ben hiçbir şeyi unutmam.", "Hmm. If you say so. But I never forget anything."),
    ][n % 3];
    tr(t, e)
}
pub fn too_late() -> &'static str {
    tr("Bitirdin ama günü geçmişti. ODİN geç kalan işe puan vermez.", "You finished it, but its day had passed. ODIN gives no points for late work.")
}
pub fn lost(n: i64) -> String {
    let p = n * PENALTY;
    if en() {
        format!("{n} task{} not done on time. You lost {p} ODIN POINTS.", if n == 1 { " was" } else { "s were" })
    } else {
        format!("{n} iş gününde yapılmadı. {p} ODİN PUANI kaybettin.")
    }
}
/// Zamanlayıcı çalınca Huginn ve Muninn'in söyledikleri.
pub fn ring_text(r: Ring, work: i64, rest: i64) -> [String; 2] {
    let (w, b) = (span(work), span(rest));
    match (r, rest, en()) {
        (Ring::WorkOver, 0, false) => [format!("{w} doldu. Ellerine sağlık."), "Çalıştığını hafızama yazdım.".into()],
        (Ring::WorkOver, 0, true) => [format!("Your {w} of work is over. Well done."), "I will remember that you worked.".into()],
        (Ring::WorkOver, _, false) => [format!("{w} doldu. Şimdi {b} mola."), "Molanın ne zaman biteceğini de unutmam.".into()],
        (Ring::WorkOver, _, true) => [format!("Your {w} of work is over. Now rest for {b}."), "I will not forget when the break ends.".into()],
        (Ring::RestOver, _, false) => [format!("Mola bitti. {w} daha çalışıyoruz."), "Yorulduysan Huginn'e söyle, ara versin.".into()],
        (Ring::RestOver, _, true) => [format!("The break is over. Let us work for {w} more."), "If you are tired, tell Huginn to pause.".into()],
    }
}

/// "14:30", "14.30", "1430", "9" gibi yazımları kabul eder.
pub fn parse_time(s: &str) -> Option<NaiveTime> {
    let s = s.trim();
    let (h, m) = if let Some((h, m)) = s.split_once([':', '.', ' ']) {
        if m.len() != 2 {
            return None;
        }
        (h.parse().ok()?, m.parse().ok()?)
    } else if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    } else if s.len() <= 2 {
        (s.parse().ok()?, 0)
    } else if s.len() <= 4 {
        let (h, m) = s.split_at(s.len() - 2);
        (h.parse().ok()?, m.parse().ok()?)
    } else {
        return None;
    };
    NaiveTime::from_hms_opt(h, m, 0)
}

pub fn day_name(d: NaiveDate) -> String {
    if en() {
        return d.format("%A, %-d %B").to_string();
    }
    const M: [&str; 12] =
        ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    const D: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
    format!("{} {} {}", d.day(), M[d.month0() as usize], D[d.weekday().num_days_from_monday() as usize])
}
/// Dar yerler için: "28 Ara Pzt"
pub fn short_day(d: NaiveDate) -> String {
    if en() {
        return d.format("%a %-d %b").to_string();
    }
    const D: [&str; 7] = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
    let full = day_name(d);
    let month: String = full.split(' ').nth(1).unwrap_or("").chars().take(3).collect();
    format!("{} {month} {}", d.day(), D[d.weekday().num_days_from_monday() as usize])
}
pub fn relative_day(d: NaiveDate, today: NaiveDate) -> String {
    match (d - today).num_days() {
        0 => tr("Bugün", "Today").into(),
        1 => tr("Yarın", "Tomorrow").into(),
        -1 => tr("Dün", "Yesterday").into(),
        _ => day_name(d),
    }
}

pub fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

pub fn path() -> PathBuf {
    let dir = std::env::var_os("HUGINN_VERI")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("HuginnMuninn"));
    dir.join("veri.json")
}

fn read() -> io::Result<Data> {
    let d = read_file();
    if let Ok(d) = &d {
        LANG.set(d.settings.lang);
    }
    d
}
fn read_file() -> io::Result<Data> {
    match fs::read(path()) {
        Ok(b) => serde_json::from_slice(&b).or_else(|_| {
            // Bozuk dosyanın üstüne yazma, kenara al.
            fs::rename(path(), path().with_file_name(format!("veri-bozuk-{}.json", now().format("%Y%m%d-%H%M%S"))))?;
            Ok(Data::default())
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Data::default()),
        Err(e) => Err(e),
    }
}

pub fn load() -> io::Result<Data> {
    let _l = NamedLock::acquire(&wide("Local\\HuginnMuninnVeri"));
    read()
}

/// Dosyayı kilitleyip değiştirir. Yazma yarıda kalırsa eski dosya durur.
pub fn update<R>(f: impl FnOnce(&mut Data) -> R) -> io::Result<(Data, R)> {
    let _l = NamedLock::acquire(&wide("Local\\HuginnMuninnVeri"));
    let mut d = read()?;
    let r = f(&mut d);
    LANG.set(d.settings.lang);
    let p = path();
    if let Some(dir) = p.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("yeni");
    fs::write(&tmp, serde_json::to_vec_pretty(&d)?)?;
    fs::rename(&tmp, &p)?;
    Ok((d, r))
}

/// Dosya kullanan testler aynı anda çalışmasın.
#[cfg(test)]
pub static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap()
    }
    #[test]
    fn saat_yazimlari() {
        let t = |h, m| NaiveTime::from_hms_opt(h, m, 0);
        for (s, e) in [("14:30", t(14, 30)), ("14.30", t(14, 30)), ("1430", t(14, 30)), ("930", t(9, 30)), ("9", t(9, 0)), (" 09:05 ", t(9, 5))] {
            assert_eq!(parse_time(s), e, "{s}");
        }
        for s in ["", "25", "12:60", "12:5", "abc", "14:3a", "12345", "ğ"] {
            assert_eq!(parse_time(s), None, "{s}");
        }
    }
    #[test]
    fn once_huginn_sonra_muninn() {
        let mut d = Data::default();
        let id = d.add_task("rapor", at(25, 0, 0).date(), parse_time("14:00"), at(25, 9, 0));
        assert_eq!(d.next_alert(at(25, 13, 59)), None);
        assert_eq!(d.next_alert(at(25, 14, 0)), Some((id, Who::Huginn)));
        d.mark_alert(id, Who::Huginn, at(25, 14, 0));
        assert_eq!(d.next_alert(at(25, 14, 2)), None);
        assert_eq!(d.next_alert(at(25, 14, 3)), Some((id, Who::Muninn)));
        d.mark_alert(id, Who::Muninn, at(25, 14, 3));
        assert_eq!(d.next_alert(at(25, 15, 0)), None);
    }
    #[test]
    fn erteleme_yeniden_calar() {
        let mut d = Data::default();
        let id = d.add_task("rapor", at(25, 0, 0).date(), parse_time("14:00"), at(25, 9, 0));
        d.mark_alert(id, Who::Huginn, at(25, 14, 0));
        d.snooze(id, at(25, 14, 1));
        assert_eq!(d.next_alert(at(25, 14, 10)), None);
        assert_eq!(d.next_alert(at(25, 14, 11)), Some((id, Who::Huginn)));
        assert_eq!(d.tasks[0].postponed, 1);
        d.set_done(id, true, at(25, 14, 12));
        assert_eq!(d.next_alert(at(25, 14, 12)), None);
    }
    #[test]
    fn odin_puani() {
        let mut d = Data::default();
        let day = |n| at(n, 0, 0).date();
        let old = d.add_task("eski", day(20), None, at(20, 9, 0));
        // Puan sisteminden önce gecikmiş iş ceza getirmez.
        assert_eq!((d.settle(at(25, 9, 0)), d.score), (0, 0));
        let a = d.add_task("zor", day(25), None, at(25, 9, 0));
        d.set_points(a, 50);
        d.set_done(a, true, at(25, 10, 0));
        d.set_done(a, true, at(25, 10, 1));
        assert_eq!((d.score, d.told.clone(), d.praise), (50, vec![50], true));
        // Geri alınca puan da haber de düşer; övgü günde bir kezdir.
        d.praise = false;
        d.set_done(a, false, at(25, 10, 2));
        assert_eq!((d.score, d.told.len()), (0, 0));
        d.set_done(a, true, at(25, 10, 3));
        assert_eq!((d.score, d.praise), (50, false));
        // Gün bitince ceza bir kez kesilir; geç biten iş puan getirmez.
        let b = d.add_task("kolay", day(25), None, at(25, 9, 0));
        let c = d.add_task("yarın", day(26), None, at(25, 9, 0));
        assert!(!d.unsettled(at(25, 23, 59)) && d.unsettled(at(26, 0, 0)));
        assert_eq!((d.settle(at(26, 0, 0)), d.settle(at(26, 0, 1)), d.score), (1, 0, 40));
        d.move_to(b, day(27));
        d.set_done(b, true, at(26, 9, 0));
        d.set_done(old, true, at(26, 9, 0));
        assert_eq!((d.score, d.told.clone()), (40, vec![50, 0, 0]));
        // Günü gelmeden ertelenen iş ceza almaz.
        d.move_to(c, day(28));
        assert_eq!((d.settle(at(28, 9, 0)), d.score), (0, 40));
        d.set_points(c, 99);
        d.set_done(c, true, at(28, 9, 0));
        assert_eq!((d.score, d.praise), (90, true));
    }
    #[test]
    fn zamanlayici() {
        let mut d = Data::default();
        d.start_timer(60, 10, at(25, 9, 0));
        assert_eq!(d.step_timer(at(25, 9, 59)), None);
        assert_eq!(d.step_timer(at(25, 10, 0)), Some(Ring::WorkOver));
        assert_eq!(d.step_timer(at(25, 10, 10)), Some(Ring::RestOver));
        // Ara verilince süre durur, sonra kaldığı yerden sürer.
        d.toggle_timer(at(25, 10, 40));
        assert_eq!(d.step_timer(at(25, 12, 0)), None);
        assert_eq!(d.timer.as_ref().unwrap().left(at(25, 12, 0)), 1800);
        d.toggle_timer(at(25, 12, 0));
        assert_eq!(d.step_timer(at(25, 12, 29)), None);
        assert_eq!(d.step_timer(at(25, 12, 30)), Some(Ring::WorkOver));
        // Bilgisayar uyuduysa döngü sessizce biter.
        assert_eq!((d.step_timer(at(25, 15, 0)), d.timer.clone()), (None, None));
        d.start_timer(15, 0, at(25, 9, 0));
        assert_eq!((d.step_timer(at(25, 9, 15)), d.timer.clone()), (Some(Ring::WorkOver), None));
        LANG.set(0);
        assert_eq!((span(90), span(60), span(15)), ("1 saat 30 dakika".into(), "1 saat".into(), "15 dakika".into()));
    }
    #[test]
    fn duzenleme() {
        let mut d = Data::default();
        let day = |n| at(n, 0, 0).date();
        let id = d.add_task("rapor", day(25), parse_time("14:00"), at(25, 9, 0));
        d.mark_alert(id, Who::Huginn, at(25, 14, 0));
        d.snooze(id, at(25, 14, 1));
        // Yazı değişince erteleme durur.
        d.edit_task(id, " rapor taslağı ", day(25), parse_time("14:00"), at(25, 14, 2));
        assert_eq!(d.tasks[0].title, "rapor taslağı");
        assert_eq!(d.next_alert(at(25, 14, 11)), Some((id, Who::Huginn)));
        // Saat değişince yeni saatte çalar; geçmiş saat çalmaz.
        d.edit_task(id, "rapor", day(25), parse_time("16:00"), at(25, 14, 2));
        assert_eq!(d.next_alert(at(25, 15, 59)), None);
        assert_eq!(d.next_alert(at(25, 16, 0)), Some((id, Who::Huginn)));
        d.edit_task(id, "rapor", day(25), parse_time("13:00"), at(25, 14, 2));
        assert_eq!(d.next_alert(at(25, 14, 3)), None);
        // Bugünün işini ileri almak ertelemedir, gelecekteki günü düzeltmek değildir.
        d.edit_task(id, "rapor", day(26), None, at(25, 14, 2));
        assert_eq!((d.tasks[0].postponed, d.tasks[0].first_date), (2, day(25)));
        let id = d.add_task("gezi", day(28), None, at(25, 9, 0));
        d.edit_task(id, "gezi", day(30), None, at(25, 9, 0));
        assert_eq!((d.tasks[1].postponed, d.tasks[1].first_date), (0, day(30)));
    }
    #[test]
    fn eski_ve_gecmis_gorevler_calmaz() {
        let mut d = Data::default();
        d.add_task("dünkü", at(24, 0, 0).date(), parse_time("10:00"), at(23, 9, 0));
        d.add_task("geçmiş saat", at(25, 0, 0).date(), parse_time("08:00"), at(25, 9, 0));
        d.add_task("saatsiz", at(25, 0, 0).date(), None, at(25, 9, 0));
        assert_eq!(d.next_alert(at(25, 9, 1)), None);
    }
    #[test]
    fn yarina_tasinan_gorev() {
        let mut d = Data::default();
        let id = d.add_task("rapor", at(23, 0, 0).date(), parse_time("14:00"), at(23, 9, 0));
        d.move_to(id, at(25, 0, 0).date());
        assert_eq!(d.next_alert(at(25, 14, 0)), Some((id, Who::Huginn)));
        assert!(muninn_text(&d.tasks[0], at(25, 0, 0).date()).contains("2 gündür"));
    }
    #[test]
    fn ingilizce_metinler() {
        LANG.set(1);
        let today = at(25, 0, 0).date();
        let mut d = Data::default();
        d.add_task("library", today, parse_time("14:00"), at(24, 8, 0));
        d.add_task("bill", at(24, 0, 0).date(), None, at(23, 8, 0));
        assert_eq!(d.greeting(today).unwrap(), "You said you would do this today: library. 1 older task is still waiting too.");
        assert_eq!(huginn_text(&d.tasks[0]), "It is 14:00. library");
        assert_eq!(muninn_text(&d.tasks[1], today), "You have put this off for 1 day: bill");
        assert_eq!((day_name(today), short_day(today)), ("Friday, 25 December".into(), "Fri 25 Dec".into()));
    }
    #[test]
    fn not_siralama() {
        let mut d = Data::default();
        ["a", "b", "c", "d"].iter().for_each(|t| d.add_note(t, at(25, 9, 0)));
        let shown = |d: &Data| d.notes.iter().rev().map(|n| n.text.clone()).collect::<String>();
        assert_eq!(shown(&d), "dcba");
        d.sort_notes(&[1, 4, 3, 2]);
        assert_eq!(shown(&d), "adcb");
        // Aramada yalnız a ve c görünürken yer değiştirme: d ve b yerinde kalır.
        d.sort_notes(&[3, 1]);
        assert_eq!(shown(&d), "cdab");
        // Bu arada silinmiş bir not sırayı bozmaz.
        d.sort_notes(&[2, 99, 3]);
        assert_eq!(shown(&d), "bdac");
    }
    #[test]
    fn selamlama() {
        let today = at(25, 0, 0).date();
        let mut d = Data::default();
        assert_eq!(d.greeting(today), None);
        d.add_task("bugün eklendi", today, None, at(25, 8, 0));
        assert_eq!(d.greeting(today), None);
        d.add_task("kütüphane", today, None, at(24, 8, 0));
        assert_eq!(d.greeting(today).unwrap(), "Bugün şunları yapacağını söylemiştin: kütüphane.");
        d.add_task("fatura", at(24, 0, 0).date(), None, at(23, 8, 0));
        assert!(d.greeting(today).unwrap().contains("kalan 1 iş"));
    }
    #[test]
    fn dosya_kaydi_ve_bozuk_dosya() {
        let _g = TEST_LOCK.lock().unwrap();
        let dir = std::env::temp_dir().join(format!("hm-test-{}", std::process::id()));
        std::env::set_var("HUGINN_VERI", &dir);
        // Aynı anda yazan süreçler birbirinin kaydını ezmemeli.
        let hs: Vec<_> = (0..8)
            .map(|i| std::thread::spawn(move || for _ in 0..5 { update(|d| d.add_note(&format!("not {i}"), at(25, 9, 0))).unwrap(); }))
            .collect();
        hs.into_iter().for_each(|h| h.join().unwrap());
        let d = load().unwrap();
        assert_eq!(d.notes.len(), 40);
        assert_eq!(d.next_id, 40);
        fs::write(path(), b"{bozuk").unwrap();
        assert_eq!(load().unwrap(), Data::default());
        assert!(fs::read_dir(&dir).unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with("veri-bozuk")));
        fs::remove_dir_all(dir).unwrap();
    }
}
