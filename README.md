# Huginn ve Muninn / Huginn and Muninn

**[Türkçe](#türkçe) | [English](#english)**

![Ana pencere / Main window](tasarim/ekran-ana.png)

![Hikâye parşömeni / The story scroll](tasarim/ekran-hikaye.png)

---

## Türkçe

Windows görev çubuğuna tüneyen iki piksel kuzgunla görev ve not takibi. Adlarını Odin'in iki kuzgunundan alırlar.

- **Huginn (düşünce):** Görevlerini tutar, saati gelince uçup haber verir.
- **Muninn (hafıza):** Notlarını ve biten işlerini saklar, Huginn'i duymazsan ikinci kez hatırlatır.

### Neler yapar?

- Kuşa tıklayınca kendi küçük penceresi açılır, görev ya da not eklersin.
- Görevine saat verirsen vakti gelince hatırlatır. 10 dakika erteleyebilirsin.
- Görev ve notları sol kenarlarındaki noktalı yerden tutup sürükleyerek sıralarsın.
- Yazdığın görevi ya da notu **Düzenle** ile sonradan değiştirirsin; görevin gününü ve saatini de.
- Her göreve 10 ile 50 arasında **Odin puanı** verirsin. Gününde bitirirsen puanı kazanırsın, günü geçen iş 10 puan götürür.
- **Zamanlayıcı** ile çalışma (15 dakikadan 2 saate) ve mola (5 ile 30 dakika) döngüsü kurarsın. Süre dolunca iki kuzgun birlikte haber verir; istediğinde ara verir ya da bitirirsin.
- 25 dakikalık odaklanma başlatınca kuşlar uçup gider, süre dolunca döner.
- Tam ekran uygulamalarda gizlenir.
- Arayüz ve kuşlar Türkçe ya da İngilizce konuşur: **Ayarlar → Dil / Language**.
- İnternet gerektirmez. Kayıtların yalnızca bilgisayarında, `%APPDATA%\HuginnMuninn\veri.json` dosyasında durur.

### Bellek kullanımı

| Durum | RAM |
|---|---|
| Yalnızca kuzgunlar (arkada) | yaklaşık 5 MB |
| Kuzgunlar ve ana pencere | yaklaşık 45 MB |

Görev Yöneticisi'nin gösterdiği değerdir; Windows 11'de, orta kuş boyuyla ölçüldü. Arayüz ayrı bir süreçtir, pencereyi kapatınca belleği geri verir.

### İndirme

1. [Releases](https://github.com/ismaileren0/huginn-muninn/releases) sayfasından `HuginnMuninn.exe` dosyasını indir.
2. Çift tıkla. Kurulum gerekmez, Windows 10 ve 11'de (64 bit) çalışır.

Program dijital olarak imzalı olmadığı için Windows "Bilgisayarınız korundu" uyarısı gösterebilir. Kaynağa güveniyorsan **Ek bilgi → Yine de çalıştır** ile açabilirsin ya da aşağıdaki gibi kendin derleyebilirsin.

Pencereyi kapatınca kuşlar çalışmaya devam eder. Tamamen kapatmak için **Kuzgunları kapat** düğmesini kullan.

### Kaynak koddan derleme

[Rust](https://rustup.rs) ve Visual Studio C++ derleme araçları gerekir.

```
cargo build --release
```

Program `target/release/HuginnMuninn.exe` olarak çıkar. Testler için `cargo test`.

---

## English

A task and note tracker with two pixel ravens that perch on your Windows taskbar. They are named after Odin's two ravens.

- **Huginn (thought):** Keeps your tasks and flies up to tell you when it is time.
- **Muninn (memory):** Keeps your notes and finished work, and reminds you again if you miss Huginn.

### What it does

- Click a raven to open its own small window and add a task or a note.
- Give a task a time and you get a reminder. You can snooze it for 10 minutes.
- Drag tasks and notes by the dotted handle on their left edge to reorder them.
- Change a task or a note later with **Edit**, including the day and time of a task.
- Give each task 10 to 50 **Odin points**. Finish it on its day to earn them; a task that misses its day costs 10 points.
- Use the **Timer** to cycle between work (15 minutes to 2 hours) and breaks (5 to 30 minutes). Both ravens tell you when time is up, and you can pause or end it whenever you want.
- Start a 25 minute focus session and the ravens fly away until time is up.
- The ravens hide while a full screen app is open.
- The app and the ravens speak Turkish or English: **Settings → Language / Dil**. The screenshots above are in Turkish.
- No internet needed. Your data stays on your computer, in `%APPDATA%\HuginnMuninn\veri.json`.

### Memory use

| State | RAM |
|---|---|
| Ravens only (in the background) | about 5 MB |
| Ravens and the main window | about 45 MB |

These are the values Task Manager shows, measured on Windows 11 with medium-sized birds. The window runs as a separate process and gives its memory back when you close it.

### Download

1. Get `HuginnMuninn.exe` from the [Releases](https://github.com/ismaileren0/huginn-muninn/releases) page.
2. Double-click it. There is nothing to install. It runs on 64-bit Windows 10 and 11.

The program is not digitally signed, so Windows may show "Windows protected your PC". If you trust the source, choose **More info → Run anyway**, or build it yourself as shown below.

The ravens keep running when you close the window. Use the **Quit** button to close the app completely.

### Build from source

You need [Rust](https://rustup.rs) and the Visual Studio C++ build tools.

```
cargo build --release
```

The program is written to `target/release/HuginnMuninn.exe`. Run the tests with `cargo test`.

---

## Klasörler / Folders

| | Türkçe | English |
|---|---|---|
| `src/` | Uygulama kodu | Application code |
| `assets/` | Programa gömülen görseller, sesler, yazı tipi | Images, sounds and font built into the program |
| `tasarim/` | Özgün çizimler ve görselleri üreten Python betikleri | Original artwork and the Python scripts that generate the images |

Kuzgun sesleri [Freesound](https://freesound.org) üzerinden, CC0 / Raven sounds from Freesound, CC0: [iwanPlays](https://freesound.org/people/iwanplays/sounds/512780/), [Bidone](https://freesound.org/people/bidone/sounds/66763/), [fudgealtoid](https://freesound.org/people/fudgealtoid/sounds/716962/)
