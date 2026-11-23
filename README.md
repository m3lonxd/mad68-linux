# MAD68 HE Studio (Rust)

**MADLIONS MAD68 HE RGB** (ve `0x373B` DuckBread kontrolcülü Hall-Effect klavyeler) için sıfır Python/Qt bağımlılıklı, saf **Rust + eframe/egui (GPU Glow)** yerel masaüstü yazılımı. **Linux, Windows ve macOS** üzerinde çalışır; hiçbir sistemde çekirdek sürücüsü kurulmaz.

## Platform Desteği

| Platform | HID katmanı | Kurulum / izin | Durum |
|---|---|---|---|
| Linux | `/dev/hidraw` + sysfs (ek bağımlılık yok) | udev kuralı: uygulamadaki **udev Kuralını Kur** düğmesi veya `sudo udev/install_udev.sh` | Gerçek donanımda test edildi |
| Windows 10/11 | `hidapi` (saf Rust, `windows-native`) | Gerekmez — `.exe`'yi çalıştırın. İmzasız olduğu için SmartScreen'de *Ek bilgi → Yine de çalıştır* | Derleme + arayüz Wine'da doğrulandı; gerçek donanım testi bekliyor |
| macOS 11+ (Intel & Apple Silicon) | `hidapi` (IOKit, paylaşımlı açılış) | İlk açılışta sağ tık → **Aç** (imzasız). İstenirse *Gizlilik ve Güvenlik → Giriş İzleme* izni | CI'da derlenir; gerçek donanım testi yok |

Ayarlar ve profiller: Linux `~/.config/mad68-linux/`, Windows `%APPDATA%\MAD68 HE Studio\`, macOS `~/Library/Application Support/MAD68 HE Studio/`.

## Tasarım & Özellikler

- **Karanlık Stüdyo Arayüzü**: Mat siyah arka plan (`#0D0E10`), `#17191D` kartlar, `#22E568` neon nane-yeşili vurgular, üst hap sekme menüsü, katlanabilir klavye sahnesi.
- **Beyaz MAD68 HE RGB + Kitsune Askısı**: Sol yanında tilki gözlü lanyard askısı, beyaz 68 tuşlu kasa, kabartmalı `MADLIONS` alt şerit, tuşların altından sızan canlı çok katmanlı RGB parıltısı ve canlı basış derinliği animasyonu.
- **Switch Performance & Switch Testing**: Radyal kadran, basışla eşzamanlı hareket eden 3B izometrik manyetik Hall-Effect switch, `Dead zone` / `Activation` göstergeleri ve `0.0–3.5 mm` yeşil alan dolgulu canlı sensör osiloskopu.
- **Tam Donanım Kontrolü**: Tetikleme (`0.10–3.50 mm`), Rapid Trigger, Dead Band, 21 RGB efekti, tuş bazlı boyama, 4 katmanlı QMK tuş atama, 16 slot SOCD/RS/OKS (+ tek tık A+D Snap Tap), Tap Dance, DKS, kuyruk korumalı makrolar ve yerel JSON profilleri (`profiles/` alt klasörü).

## Donanım BOOST (deneysel)

Üreticinin web sürücüsü parlaklığı 210'da keser. Parlaklık kaydırıcısının 211–500 aralığı, **Donanım BOOST** açıkken klavyeye 255'e kadar gerçek parlaklık gönderir (≈ %21 fazla LED akımı) ve renkli efektlerde RGB kanallarını da güçlendirir.

- Flash'a hiçbir zaman 210 üstü yazılmaz: *Flash Kaydet* önce 210'luk bir kopya kaydeder, sonra canlı boost'u geri uygular. Klavye takıldığında hep güvenli açılır; uygulama bağlanınca boost'u yeniden uygular.
- Boost'tan sonra parlaklık klavyeden geri okunur. Firmware 210 üstünü reddederse BOOST kendiliğinden kapanır ve bunu bildirir.
- Boost'tan sonraki 6 sn içinde klavye USB'den düşerse (güç sınırı / reset) BOOST otomatik kapatılır.

## Derleme ve Çalıştırma

```bash
# Birim testleri
cargo test

# Release derleme
cargo build --release

# Salt okunur donanım taraması
./target/release/mad68-studio --probe

# Grafik arayüz
./target/release/mad68-studio
```

Windows için Linux'tan çapraz derleme: `cargo build --release --target x86_64-pc-windows-gnu` (`mingw-w64` gerekir).

### Hazır paketler (GitHub Actions)

- `main`'e her push: Linux testleri + Linux paketi.
- **Actions → build → Run workflow** veya `v*` etiketi: Linux `.tar.gz`, Windows `.zip` (`.exe`), macOS evrensel `.app` (`.zip`) üretilir.
- `v*` etiketi (örn. `git tag v0.3.0 && git push --tags`) ayrıca bu üç paketle bir GitHub Release oluşturur.
