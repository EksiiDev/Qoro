# Qoro Tasarım Sistemi v2 — Warm Dusk Pastel (Catppuccin Mocha × Impeccable)

Bu tasarım sistemi, Qoro'nun ilk sürümündeki yüksek kontrastlı neon ve oval rozet ağırlıklı ("AI-made") estetiği tamamen kaldırıp yerine **sakin, göz yormayan pastel tonlar** ve **insan eliyle tasarlanmış yerel (native) mobil arayüz** ilkelerini getirir.

---

## 1. Referans Alınan Açık Kaynak Tasarım Repoları

Tüm tasarım kararları `tools/` dizinine (`.gitignore` kapsamında, ana repoya dahil edilmeden) kurulan aşağıdaki yüksek yıldızlı açık kaynak repolardan türetilmiştir:

| Repo | Rolü | Qoro'ya Katkısı |
|---|---|---|
| [`catppuccin/palette`](https://github.com/catppuccin/palette) (`catppuccin/catppuccin` ~20k+ ★) | Sakin pastel renk sistemi | Resmi **Catppuccin Mocha** pastel renk paleti (`Crust`, `Mantle`, `Base`, `Lavender`, `Green/Sage`, `Peach`, `Red/Rose`, `Teal`, `Text`, `Subtext0`) |
| [`pbakaus/impeccable`](https://github.com/pbakaus/impeccable) | Anti-AI-slop & native craft rehberi | `quieter.md`, `distill.md`, `craft-floor.md`, `colorize.md`, `android.md` ve `ios.md` kuralları; kart-içinde-kart yasağı, rozet temizliği, tipografi & kontrast disiplini |
| [`Leonxlnx/taste-skill`](https://github.com/Leonxlnx/taste-skill) | Tasarım zevki & görsel sadelik | Şablon/AI izlerini ("tells") temizleme, tek sistem tutarlılığı, sakin hiyerarşi |
| [`lucide-icons/lucide`](https://github.com/lucide-icons/lucide) (~26k+ ★) | Android 24×24 stroke ikon seti | `QoroIcons.kt` içine gömülen 28 resmi Lucide + Qoro vektör ikonu (iOS'ta eşdeğer yerel SF Symbols) |
| [`svg/svgo`](https://github.com/svg/svgo) (~22.8k+ ★) & [`linebender/resvg`](https://github.com/linebender/resvg) (~4.2k+ ★) | Vektör optimizasyonu & yüksek DPI raster | `assets/brand/qoro-icon.svg` / `qoro-mark.svg` optimizasyonu ve 1024×1024 iOS / Android mipmap üretimi |
| [`javierbyte/visual-center`](https://github.com/javierbyte/visual-center) (~1.4k+ ★) & [`mankidev/antialgorithm`](https://github.com/mankidev/antialgorithm) (~1.3k+ ★) & [`zhangyu1818/appicon-forge`](https://github.com/zhangyu1818/appicon-forge) (~1k+ ★) | Optik merkezleme & anti-slop marka ikonu | **Squircle-Aperture Q** uygulama ikonunun optik dengelemesi ve klise dışı donanım estetiği |

---

## 1.5. Uygulama İkonu ve Marka İşareti (Squircle-Aperture Q)

- **Geometri:** Qoro'nun 16dp yuvarlatılmış yüzey dilini yansıtan açık köşeli **Squircle-Aperture Q** — sıcak lavanta (`#B4BEFE`) açık halka (çamurlaşmayan açık stereo kanalı temsil eder) ve sağ-alt açıklıktan net negatif boşlukla geçen adaçayı (`#A6E3A1`) diyagonal ses kapsülü (canlı ses sinyali + `Q` kuyruğu).
- **Yüzey:** Sıcak karanlık anodize mat zemin (`#25273D` → `#181928` → `#11111B`), sıfır neon parlama ve sıfır jenerik kulaklık/mikrofon klipartı.
- **Platform Varlıkları:**
  - **Ana Vektörler:** `assets/brand/qoro-icon.svg` ve `assets/brand/qoro-mark.svg`
  - **Android:** `mipmap-anydpi-v26/ic_launcher.xml` + `ic_launcher_round.xml` (108dp Adaptive, `28.98dp < 33dp` güvenli daire içinde), Android 13+ `<monochrome>`, 5 yoğunlukta fallback PNG (`mdpi`–`xxxhdpi`), `drawable/ic_stat_qoro.xml` bildirim ikonu ve `QoroLogoMark` Compose bileşeni.
  - **iOS:** `ios/Resources/Assets.xcassets/AppIcon.appiconset/AppIcon-1024.png` (opak 1024×1024 evrensel AppIcon) ve `QoroLogoMark` SwiftUI bileşeni.

---

## 2. "AI Gibi Görünmeme" (Anti-Slop) Tasarım İlkeleri

`pbakaus/impeccable` (`distill.md`, `quieter.md`, `craft-floor.md`) doğrultusunda aşağıdaki kalıplar **kesin olarak yasaklanmıştır**:

1. **Oval Durum Rozeti (Pill Badge) Spam'ı Yok:** `KONUŞUYOR`, `ÖNERİLEN`, `STEREO`, `⚡ UDP 443`, `AKTİF`, `MONO`, `SUSTURULDU` gibi her bilginin etrafına oval çerçeveli rozet koymak yerine doğal görsel işaretler kullanılır:
   - **Konuşan kişi:** Avatar etrafında ince pastel adaçayı (`#A6E3A1`) halka + sağda minimal 3 çubuklu ses dalgası ve sade alt yazı (`Konuşuyor`).
   - **Ağ telemetrisi:** Oda kodunun hemen altında tek satır sade durum metni (`● 14 ms · UDP 443 · 36k`), kutusuz ve şimşek rozetsiz.
   - **Önerilen / Aktif ses profili:** Apple AirPods / Material Liste düzeninde sağda sade onay işareti (`✓`) ve alt satırda lavanta rengi `Önerilen` notu.
2. **Her Şeyi Çerçeveli Karta Kapatma (Card-in-Card) Yok:** İç içe kartlar ve her blokta 1px neon kenarlıklar kaldırıldı. Bunun yerine koyu zemin (`#11111B`) üzerinde yumuşak ton farkıyla ayrılan **gruplu inset listeler** (`#181825`) ve satır arası saç teli ayırıcılar (`#262738`) kullanılır.
3. **Neon / Aşırı Doygun Renk Yok:** Elektrik camgöbeği (`#06B6D4`), parlak yeşil (`#22C55E`) ve sert kırmızı (`#EF4444`) tamamen kaldırıldı; düşük doygunluklu **Catppuccin Mocha** pastel tonlarına geçildi.
4. **Bağıran Büyük Harf Etiketleri Yok:** Bölüm başlıkları sakin cümle düzenindedir (`Katılımcılar`, `Ses yönlendirme`, `Mikrofon`, `Gelişmiş`). Monospace + tabular rakamlar yalnızca gerçek ölçümlerde (`14 ms`, `%100`, `-38 dB`, `QORO-7X4K`) kullanılır.
5. **Sıfır Isınma / Sıfır GPU Yükü Korunur:** Sürekli 60fps bulanıklaştırma (glassmorphism blur), glow gölgeleri, Lottie veya parçacık animasyonları yoktur. Arka planda `setUiVisible(false)` ile UI metre güncellemeleri tamamen durdurulur.

---

## 3. Renk Paleti (Catppuccin Mocha — Warm Dusk Pastel)

Tüm renkler WCAG AA / AAA kontrast eşiklerini karşılar ve OLED ekranlarda düşük güç tüketimini korurken saf siyah (`#000000`) üzerindeki sert parlamayı (halation) ortadan kaldırır.

| Token (Android / iOS) | Catppuccin Rolü | Hex | Kullanım Amacı | Kontrast (`#11111B` / `#181825`) |
|---|---|---|---|---|
| `Canvas` / `canvas` | Mocha Crust | `#11111B` | Ana ekran zemini (sıcak koyu zemin) | — |
| `SurfaceGroup` / `surfaceGroup` | Mocha Mantle | `#181825` | Gruplu liste / form alanı yüzeyi | — |
| `SurfaceControl` / `surfaceControl` | Mocha Base | `#1E1E2E` | Giriş alanları, segment arka planı, buton yüzeyi | — |
| `SurfaceActive` / `surfaceActive` | Mocha Surface0 | `#2A2B3D` | Aktif segment, seçili satır, dokunma yüzeyi | — |
| `Divider` / `divider` | Hairline | `#27283A` | Grup içi ince satır ayırıcı (1dp / 0.5pt) | — |
| `TextPrimary` / `textPrimary` | Mocha Text | `#CDD6F4` | Ana metin ve başlıklar (sıcak kırık beyaz) | 13.1:1 / 12.2:1 (AAA) |
| `TextSecondary` / `textSecondary` | Mocha Subtext0 | `#A6ADC8` | Açıklamalar, ikincil bilgiler, bölüm başlıkları | 8.2:1 / 7.6:1 (AAA) |
| `TextMuted` / `textMuted` | Mocha Overlay1+ | `#8B91AA` | İpuçları, yer tutucular, birim etiketleri | 5.7:1 / 5.3:1 (AA+) |
| `AccentLavender` / `accentLavender` | Mocha Lavender | `#B4BEFE` | Ana etkileşim rengi (CTA, slider, aktif ikon, vurgu) | 10.6:1 ink `#11111B` (AAA) |
| `AccentLavenderSoft` | Lavender %14 | `#24263B` | Seçili profil satırı / pasif odak yüzeyi | — |
| `VoiceSage` / `voiceSage` | Mocha Green | `#A6E3A1` | Konuşma halkası, ses seviyesi çizgisi, sağlıklı UDP noktası | 12.8:1 ink `#11111B` (AAA) |
| `VoiceSageSoft` | Sage %14 | `#1D2B27` | Aktif PTT / bağlı durum yumuşak yüzeyi | — |
| `RouteTeal` / `routeTeal` | Mocha Teal | `#94E2D5` | Stereo / LE Audio kulaklık ikon tonu | 12.4:1 |
| `WarnPeach` / `warnPeach` | Mocha Peach | `#FAB387` | HFP mono uyarısı, TCP yedek bağlantı göstergesi | 10.9:1 |
| `WarnPeachSoft` | Peach %13 | `#2B2220` | Uyarı satırı yumuşak arka planı | 8.5:1 (AAA) |
| `DangerRose` / `dangerRose` | Mocha Red | `#F38BA8` | Mikrofon kapalı, odadan ayrılma, hata mesajı | 8.4:1 |
| `DangerRoseSoft` | Rose %14 | `#2B1E27` | Susturulmuş mikrofon / çıkış düğmesi yüzeyi | 6.4:1 (AA+) |

---

## 4. Tipografi ve Ölçek

- **Android:** Sistem Roboto (`sp` birimleri, Material 3 type scale uyumlu) + ölçümlerde `FontFamily.Monospace` ve `tnum`.
- **iOS:** Sistem SF Pro (Dynamic Type uyumlu semantik stiller) + ölçümlerde `.monospacedDigit()`.
- **Web Önizleme (`docs/ui-preview.html`):** `IBM Plex Sans` + ölçümlerde `IBM Plex Mono` / `tabular-nums`.

| Stil | Boyut / Ağırlık | Kullanım |
|---|---|---|
| Wordmark (`qoro`) | 24sp / SemiBold, `-0.03em` | Bağlantı ekranı sade marka başlığı |
| Ekran / Oda Başlığı | 20sp / SemiBold, `-0.02em` | Oda kodu (`QORO-7X4K`), ayar başlıkları |
| Bölüm Başlığı | 13sp / Medium (`TextSecondary`) | Grupların üstündeki sakin cümle düzeni başlıklar |
| Satır Başlığı | 15sp / Medium (`TextPrimary`) | Katılımcı adı, ses profili, ayar satırı |
| Satır Alt Metni | 13sp / Regular (`TextSecondary`) | Profil açıklaması, donanım bilgisi, konuşma durumu |
| Ölçüm / Telemetri | 12sp / Medium Monospace (`tnum`) | `14 ms · UDP 443 · 36k`, `%100`, `-38 dB` |

---

## 5. Ekran Mimarisi

1. **Bağlantı Ekranı (`ConnectScreen` / `ConnectView`):**
   - Üstte yalnızca sade `qoro` başlığı (pastel lavanta vurgu noktası ile) ve sağda ayarlar ikonu — gereksiz marka rozet kutusu yok.
   - Tek satır sakin donanım bilgisi (ör. `Galaxy Buds3 Pro · BT LE Audio öneriliyor`).
   - Yumuşak segment seçici (`Oda Kur` / `Odaya Katıl`).
   - Tüm bağlantı alanları tek bir gruplu inset form yüzeyinde (`#181825`), aralarında ince ayırıcılar; oda kodu satırında doğrudan `Yapıştır` metin aksiyonu.
   - Altta tek belirgin pastel lavanta (`#B4BEFE`) ana eylem düğmesi.
2. **Aktif Oda Ekranı (`RoomScreen` / `RoomView`):**
   - Üstte oda kodu + kopyala/QR/ayar ikon düğmeleri; hemen altında kutusuz tek satır telemetri (`● 14 ms · UDP 443 · 36k`).
   - Tek satır sakin ses yönlendirme şeridi (`BT LE Audio · Stereo oyun sesi` + `Değiştir ›`).
   - Gruplu katılımcı listesi: her kişide baş harfli yumuşak pastel avatar (konuşurken adaçayı halka), isim, sade durum metni (`Konuşuyor` / `Sessiz`), sağda 3 çubuklu minimal ses göstergesi ve sade susturma düğmesi; kişi satırına dokununca veya alt satırda yumuşak lavanta ses seviyesi kaydırıcısı.
   - Altta ince 3dp/3pt ses seviyesi çizgisi + 3'lü ergonomik kontrol çubuğu: **Ses Modu (52dp yuvarlak)** · **Ana Mikrofon / Bas-Konuş düğmesi** · **Odadan Ayrıl (52dp pastel gül yuvarlak)**.
3. **Ses Profili Seçici (`ProfileSheet` / `ProfilePickerView`):**
   - Gruplu inset liste; her profilde sade başlık, net 1 satırlık açıklama, desteklenen önerilen seçenekte satır içi `Önerilen` lavanta notu ve seçili olanda sağda onay işareti (`✓`). HFP/OS-AEC seçilirse altta yumuşak şeftali (`#FAB387`) satır içi bilgilendirme.
4. **Ses & Ağ Ayarları (`AudioSettingsScreen` / `AudioSettingsView`):**
   - Native iOS / Material ayarlar düzeninde 3 temiz grup: `Konuşma ve mikrofon`, `Ses işleme`, `Sistem ve pil` (Android'de yüzer PTT + pil optimizasyonu).
5. **Yüzer Oyun İçi PTT Hapı (`FloatingPttService`):**
   - `#D9181825` yarı saydam koyu kapsül, ince `1dp` pastel kenarlık (`#A6E3A1` açık/konuşuyor, `#B4BEFE` bas-konuş beklemede, `#F38BA8` sessiz).
