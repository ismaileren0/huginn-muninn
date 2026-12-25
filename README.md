# Huginn ve Muninn

Windows görev çubuğuna tüneyen iki piksel kuzgunla görev ve not takibi.

- **Huginn (düşünce):** Görevlerini tutar, saati gelince uçup haber verir.
- **Muninn (hafıza):** Notlarını ve biten işlerini saklar, Huginn'i duymazsan ikinci kez hatırlatır.

![Ana pencere](tasarim/ekran-ana.png)

![Hikâye parşömeni](tasarim/ekran-hikaye.png)

## Derleme

Windows 10/11 ve [Rust](https://rustup.rs) gerekir.

```
cargo build --release
```

Program `target/release/HuginnMuninn.exe` olarak çıkar. Kuşlar arkada yaklaşık 7 MB bellek kullanır; arayüz ayrı bir süreçtir, kapanınca belleğini geri verir.

Kayıtlar yalnızca bilgisayarında, `%APPDATA%\HuginnMuninn\veri.json` dosyasında durur.

## Test

```
cargo test
```

## Klasörler

- `src/`: uygulama
- `assets/`: programa gömülen görseller, sesler ve yazı tipi
- `tasarim/`: özgün çizimler ve görselleri üreten Python betikleri
