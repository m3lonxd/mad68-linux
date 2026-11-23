# MAD68 HE Studio (Rust)

**MADLIONS MAD68 HE RGB** (ve `0x373B` DuckBread kontrolcülü Hall-Effect klavyeler) için sıfır Python/Qt bağımlılıklı, saf **Rust + eframe/egui (GPU Glow)** + saf Linux `/dev/hidraw` yerel masaüstü yazılımı.

## Tasarım & Özellikler

- **Karanlık Stüdyo Arayüzü**: Mat siyah arka plan (`#0D0E10`), `#17191D` kartlar, `#22E568` neon nane-yeşili vurgular, üst hap sekme menüsü, katlanabilir klavye sahnesi.
- **Beyaz MAD68 HE RGB + Kitsune Askısı**: Sol yanında tilki gözlü lanyard askısı, beyaz 68 tuşlu kasa, kabartmalı `MADLIONS` alt şerit, tuşların altından sızan canlı çok katmanlı RGB parıltısı ve canlı basış derinliği animasyonu.
- **Switch Performance & Switch Testing**: Radyal kadran, basışla eşzamanlı hareket eden 3B izometrik manyetik Hall-Effect switch, `Dead zone` / `Activation` göstergeleri ve `0.0–3.5 mm` yeşil alan dolgulu canlı sensör osiloskopu.
- **Tam Donanım Kontrolü**: Tetikleme (`0.10–3.50 mm`), Rapid Trigger, Dead Band, 21 RGB efekti, tuş bazlı boyama, 4 katmanlı QMK tuş atama, 16 slot SOCD/RS/OKS (+ tek tık A+D Snap Tap), Tap Dance, DKS, kuyruk korumalı makrolar ve yerel JSON profilleri (`~/.config/mad68-linux/profiles/`).

## Derleme ve Çalıştırma

```bash
# Birim testleri
cargo test

# Release derleme
cargo build --release

# Salt okunur donanım taraması
./target/release/mad68-linux --probe

# Grafik arayüz
./target/release/mad68-linux
```
