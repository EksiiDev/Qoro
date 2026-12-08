<p align="left">
  <img src="assets/brand/qoro-icon.svg" alt="Qoro App Icon" width="76" height="76" />
</p>

# Qoro

**Düşük kaynak tüketimli, sıfır oyun-sesi çamurlaşmalı, gecikmesiz ve kesintisiz çapraz platform (Android + iOS + PC) mobil oyun ses programı.**

Qoro; arkadaşlarla oyun oynarken WhatsApp veya ağır ses uygulamalarının yarattığı **aşırı ısınma**, **pil tüketimi** ve **oyun sesinin 16 kHz mono'ya düşüp çamurlaşması** sorunlarını çözmek için saf **Rust** ses çekirdeği ve kendi barındıracağın (self-hosted) ultra-hafif aktarıcı sunucu üzerine inşa edilmiştir.

---

## Öne Çıkan Özellikler

- **Isınmayan Saf Rust Ses Motoru (`qoro-core` + UniFFI):**
  - **Opus 48 kHz mono** (36 kbps VBR, in-band FEC, PLC) ve konuşulmadığında **DTX** + **RMS `-55 dBFS` ön-kapısı** (%0 gereksiz CPU).
  - Opsiyonel **RNNoise (`nnnoiseless`)** gürültü bastırma ve kişi başı `%0–%200` ses seviyesi karıştırıcısı.
  - Oyun ön plandayken arka plan arayüz metrik güncellemelerini durdurur (**%0 UI CPU**).
- **Oyun Sesi Çamurlaşmasına Karşı 6 Akıllı Ses Profili:**
  - **Bluetooth LE Audio (LC3)** (`Android 13+`): `startBluetoothSco()` çağırmadan `TYPE_BLE_HEADSET` ile hem stereo oyun sesi hem kulaklık mikrofonu.
  - **iOS 26+ AirPods HD Mic + Stereo:** `.bluetoothHighQualityRecording` desteğiyle kulaklık mikrofonu + yüksek kaliteli ses.
  - **BT Stereo Oyun Modu:** Klasik Bluetooth kulaklıklarda A2DP Stereo oyun sesini korur, mikrofon olarak telefon mikrofonunu (80 Hz HPF + netlik EQ ile) kullanır.
  - **Kablolu / USB-C / 2.4 GHz:** Sıfır yankı, tam 48 kHz stereo oyun sesi.
  - **Hoparlör Saf Oyun Sesi:** `RemoteIO` / `MODE_NORMAL` + saf Rust yazılımsal yankı engelleme (`aec3`).
  - **Hoparlör OS AEC & Klasik BT HFP:** İsteğe bağlı donanımsal alternatifler (kullanıcı profil ekranından istediği an oda kopmadan geçiş yapabilir).
- **Kesintisiz Ağ & Uçtan Uca Oturum Şifrelemesi (`qoro-protocol` & `qoro-server`):**
  - Birincil **UDP `443`** rölesi (15 sn adaptif keepalive, anti-spoofing doğrulamalı Wi-Fi ↔ 4G/5G roaming) + UDP engelli ağlarda otomatik **WSS/TCP** yedeği.
  - Her pakette `ChaCha20-Poly1305` AEAD kimlik doğrulaması ve paket tipi bazlı kayan pencere replay koruması; sunucu sesi asla decode etmez.
  - Argon2id oda PIN koruması, `qoro://join?...` QR / tek tık davet linki, Android oyun-üstü yüzer PTT hapı.
- **Warm Dusk Pastel Arayüz & Çok Katmanlı Güvenlik:**
  - [Catppuccin Mocha](https://github.com/catppuccin/palette) pastel tonları ve [pbakaus/impeccable](https://github.com/pbakaus/impeccable) native tasarım kurallarıyla hazırlanmış göz yormayan arayüz ([DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md), [ui-preview.html](docs/ui-preview.html)).
  - **Trivy**, **Gitleaks**, **RustSec `cargo-audit`**, **`mobsfscan`** ve **Semgrep** ile taranmış; Android Keystore AES-256-GCM ve iOS Keychain entegrasyonlu ([SECURITY_AUDIT_REPORT.md](docs/SECURITY_AUDIT_REPORT.md)).

---

## Depo Yapısı

| Dizin / Dosya | Açıklama |
| :--- | :--- |
| [`crates/qoro-protocol`](crates/qoro-protocol) | 22B başlık, `ChaCha20-Poly1305`, replay penceresi, kontrol protokolü ve `qoro://` davet URI ayrıştırıcısı |
| [`crates/qoro-server`](crates/qoro-server) | Axum `/ws` + `/health`, Argon2id PIN doğrulaması ve `443/udp` sıfır-decode röle sunucusu |
| [`crates/qoro-core`](crates/qoro-core) | `rusty-opus`, `nnnoiseless`, `aec3`, C-ABI kilitsiz ring-buffer FFI (`qoro_audio.h`) ve UniFFI köprüsü |
| [`crates/qoro-cli`](crates/qoro-cli) | Otomatik RTT/roaming benchmark ve Windows WASAPI canlı ses istemcisi |
| [`android/`](android) | Jetpack Compose, Oboe C++ ses köprüsü, `AndroidKeyStore`, LE Audio yönlendirme ve yüzer PTT servisi |
| [`ios/`](ios) | SwiftUI, XcodeGen (`project.yml`), CoreAudio (`RemoteIO`/`VoiceProcessingIO`) ve iOS Keychain |
| [`deploy/`](deploy) | `Dockerfile`, HTTP/3 kapalı `Caddyfile`, `systemd` servisi ve tek komutluk `setup-vps.sh` |
| [`docs/`](docs) | VDS kurulum rehberi, SideStore rehberi, tasarım sistemi, HTML önizleme ve güvenlik raporu |

---

## Hızlı Başlangıç

1. **VDS Kiralama ve Sunucu Kurulumu:** Sıfırdan VDS seçimi, DNS ayarları (Cloudflare uyarısı dahil), tek komut kurulum ve telefonlara yükleme adımları için **[VDS Kurulum Rehberi](docs/VDS_KURULUM.md)** belgesini izle.
2. **Android Uygulaması:** GitHub **Releases** sayfasından `Qoro-android.apk` dosyasını indirip kur.
3. **iPhone (Ücretsiz SideStore ile):** GitHub **Releases** sayfasından `Qoro.ipa` (ve `apps.json`) dosyasını indirip **[SideStore Kurulum Rehberi](docs/SIDESTORE_KURULUM.md)** adımlarını uygula.

---

## Yerel Geliştirme ve Testler

```bash
# Rust format, Clippy ve tüm birim/entegrasyon testleri
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

```powershell
# 5 katmanlı yerel güvenlik taraması (Windows)
powershell -ExecutionPolicy Bypass -File scripts\security-audit.ps1
```

## Lisans

Bu proje [MIT Lisansı](LICENSE) ile lisanslanmıştır.
