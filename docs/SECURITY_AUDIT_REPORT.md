# Qoro — Çok Katmanlı Güvenlik Denetim Raporu (Aşama C / Faz 7)

Bu rapor, Qoro (`com.qoro.voice`) sunucu, ağ protokolü, paylaşımlı Rust ses çekirdeği, Android/iOS istemcileri, VPS dağıtımı ve GitHub Actions CI/CD hatlarının yüksek yıldızlı açık kaynak güvenlik tarayıcıları ve derin kod denetimi ile incelenip sertleştirilme sonuçlarını belgeler.

---

## 1. Kullanılan Açık Kaynak Güvenlik Tarayıcıları

Yerel araçlar `.gitignore` içindeki `tools/scanners/` dizinine kurulmuş ve tek komutluk yerel denetim betiği ([security-audit.ps1](file:///c:/Users/Kerem/Desktop/SesProgrami/scripts/security-audit.ps1)) ile CI iş akışı ([security-scan.yml](file:///c:/Users/Kerem/Desktop/SesProgrami/.github/workflows/security-scan.yml)) oluşturulmuştur.

| Tarayıcı (GitHub) | Yıldız | Sürüm | İlk Tarama | Sertleştirme Sonrası Sonuç |
| :--- | :---: | :--- | :--- | :--- |
| **`aquasecurity/trivy`** | ~30.000+ ⭐ | `0.77.0` | `Cargo.lock` 1 LOW (`atty`), `Dockerfile` 1 LOW (`DS-0026`) | **PASS** — **0 Vulnerability, 0 Misconfig, 0 Secret** |
| **`gitleaks/gitleaks`** | ~20.000+ ⭐ | `8.30.1` | 0 sızıntı | **PASS** — **0 leaks found** (`~615.23 KB`, [`.gitleaks.toml`](file:///c:/Users/Kerem/Desktop/SesProgrami/.gitleaks.toml)) |
| **`rustsec/rustsec` (`cargo-audit`)** | Resmi Rust | `0.23.0` | 1 zafiyet (`RUSTSEC-2026-0293`), 3 uyarı | **PASS** — **0 vulnerabilities** (`297` bağımlılık; 1 opsiyonel `uniffi` derleme uyarısı) |
| **`MobSF/mobsfscan`** | OWASP MASVS | `1.2.0` | 2 **ERROR** (`StrandHogg` 1.0 & 2.0 `CWE-1021`), 6 `INFO` | **PASS** — **0 ERROR, 0 WARNING** (yalnızca 6 bilgilendirme `INFO`) |
| **`semgrep/semgrep`** | ~12.000+ ⭐ | `1.172.0` | `2–3` blocking (`detect-insecure-websocket` in `transport.rs`) | **PASS** — **0 findings (`0 blocking`)** (`79` dosya, `59` kural) |
| **`MobSF/Mobile-Security-Framework-MobSF`** | ~19.000+ ⭐ | Docker (APK/IPA) | — | Derlenmiş APK/IPA çıktıları GitHub Actions'tan alındığında çalıştırılır (Bölüm 5) |

---

## 2. Kapatılan Bağımlılık Zafiyetleri (CVE / RustSec)

1. **`RUSTSEC-2026-0293` (`ringbuf 0.4.8` → `0.5.3`) — KAPATILDI:**
   - **Risk:** `Consumer::skip` ve `Consumer::clear` içinde drop panic anında double-free / use-after-free.
   - **Çözüm:** [qoro-core/Cargo.toml](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-core/Cargo.toml) içinde `ringbuf = "0.5"` yükseltmesi yapılıp `Cargo.lock` `0.5.3` sürümüne kilitlendi.
2. **`GHSA-g98v-hv3f-hcfr` / `RUSTSEC-2021-0145` / `RUSTSEC-2024-0375` (`atty 0.2.14`) — KAPATILDI:**
   - **Risk:** `atty` içindeki hizalanmamış okuma (unsound) ve bakımsız paket zinciri.
   - **Kök Neden:** `nnnoiseless` varsayılan `bin` özelliği CLI bağımlılıklarını (`clap v3` → `atty`, `hound`, `winapi`) mobil çekirdeğe çekiyordu.
   - **Çözüm:** [qoro-core/Cargo.toml](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-core/Cargo.toml) içinde `nnnoiseless = { version = "0.5", default-features = false }` yapılarak **23 gereksiz geçişli paket** (tüm `atty`, `clap v3`, `dasp`, `hound`, `winapi` zinciri) bağımlılık ağacından tamamen temizlendi ve mobil binary küçültüldü.
3. **Kalan Tek `cargo-audit` Uyarısı (`RUSTSEC-2026-0374` — `basic-toml 0.1.10`, `unmaintained`):**
   - **İnceleme:** `cargo tree --all-features --target all -i basic-toml` çıktısına göre `basic-toml`, yalnızca `uniffi --features bindgen` (`uniffi_bindgen → askama → askama_derive`) proc-macro zinciriyle derleme sırasında kullanılan opsiyonel bir bağımlılıktır. `qoro-server` sunucusuna veya Android/iOS runtime ikili dosyalarına girmez ve çalışma zamanı güvenliği / CVE riski taşımaz.

---

## 3. Protokol, Sunucu, Çekirdek ve Mobil Sertleştirmeler

### Sunucu, Kripto ve Çekirdek (`crates/`)
- **Paket Trailing-Byte Engeli:** [crypto.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-protocol/src/crypto.rs) `open_packet` içinde `wire_packet.len() < expected_total` kontrolü `wire_packet.len() != expected_total` olarak sıkılaştırıldı.
- **Paket Tipi Bazlı İzole Replay Pencereleri:** [state.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-server/src/state.rs) içinde `rx_replay: [ReplayWindow; 4]` (Audio, Ping, Pong, Keepalive ayrı slotlar) ve [transport.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-core/src/transport.rs) içinde `(peer_id, packet_type)` anahtarlı replay penceresi kullanıldı; konuşma paketleri `seq > 64` olduğunda kontrol/ping paketlerinin düşme bug'ı giderildi.
- **WS Slowloris & Proxy Spoofing Koruması:** [ws.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-server/src/ws.rs) içinde `X-Forwarded-For` yalnızca `peer_addr.ip().is_loopback()` olduğunda en sağdaki proxy IP'si olarak okunur ve kimlik doğrulama için **10 saniyelik `auth_deadline`** uygulanır.
- **Argon2id PIN & Oda Kapasitesi DoS Koruması:** [state.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-server/src/state.rs) içinde `MAX_ROOMS = 512`, `MAX_PIN_LEN = 64` sınırları ve `sanitize_display_name` kontrol karakteri filtresi eklendi.
- **Sıfır Güvensiz Uzak WebSocket (`wss://` Zorunluluğu):** [transport.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-core/src/transport.rs) `resolve_endpoints`, yalnızca `127.0.0.1` / `localhost` / `::1` loopback için düz WebSocket'e izin verir; diğer tüm uzak sunucularda düz WebSocket'i reddedip TLS (`wss://`) zorunlu kılar.
- **Davet URI ve C-ABI Sınır Kontrolleri:** [invite.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-protocol/src/invite.rs) içinde `1024` karakter URI limiti + kontrol karakteri reddi; [ffi_audio.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-core/src/ffi_audio.rs) içinde `MAX_FFI_FRAMES = 48_000` tavanı ve [oboe_bridge.cpp](file:///c:/Users/Kerem/Desktop/SesProgrami/android/app/src/main/cpp/oboe_bridge.cpp) içinde JNI `profileId` `[0, 5]` sınır kontrolü eklendi.

### Android & iOS İstemcileri
- **StrandHogg Task Hijacking (`CWE-1021`) Kapatıldı:** [AndroidManifest.xml](file:///c:/Users/Kerem/Desktop/SesProgrami/android/app/src/main/AndroidManifest.xml) içinde `MainActivity` için `android:launchMode="singleInstance"` ve `android:taskAffinity=""` tanımlandı.
- **Cleartext Trafik ve Yedekleme Kapatıldı:** [network_security_config.xml](file:///c:/Users/Kerem/Desktop/SesProgrami/android/app/src/main/res/xml/network_security_config.xml) (`cleartextTrafficPermitted="false"`), `android:usesCleartextTraffic="false"`, `android:fullBackupContent="false"`, iOS [project.yml](file:///c:/Users/Kerem/Desktop/SesProgrami/ios/project.yml) içinde `NSAllowsArbitraryLoads: false` tanımlandı.
- **Sunucu Erişim Anahtarının Donanım / Keychain Kasasına Taşınması:**
  - **Android:** [SecureSecretStore.kt](file:///c:/Users/Kerem/Desktop/SesProgrami/android/app/src/main/java/com/qoro/voice/audio/SecureSecretStore.kt) (`AndroidKeyStore` AES-256-GCM) oluşturuldu; [QoroSessionHolder.kt](file:///c:/Users/Kerem/Desktop/SesProgrami/android/app/src/main/java/com/qoro/voice/ui/QoroSessionHolder.kt) eski düz metin `secret` anahtarını otomatik şifreli `secret_enc` alanına taşıyıp siler.
  - **iOS:** [QoroKeychain.swift](file:///c:/Users/Kerem/Desktop/SesProgrami/ios/Sources/Audio/QoroKeychain.swift) (`Security.framework`, `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`) oluşturuldu; [QoroViewModel.swift](file:///c:/Users/Kerem/Desktop/SesProgrami/ios/Sources/UI/QoroViewModel.swift) `UserDefaults` üzerindeki eski `qoro.secret` anahtarını Keychain'e taşıyıp temizler.

### VPS Altyapısı ve GitHub Actions
- **`Dockerfile` (`DS-0026`) & Lockfile Koruması:** [Dockerfile](file:///c:/Users/Kerem/Desktop/SesProgrami/deploy/Dockerfile) `Cargo.lock` + `cargo build --release --locked` ve bağımlılıksız `qoro-server --healthcheck` ([main.rs](file:///c:/Users/Kerem/Desktop/SesProgrami/crates/qoro-server/src/main.rs)) `HEALTHCHECK` talimatını içerir.
- **Caddy HTTP Güvenlik Başlıkları & En Az Ayrıcalık Ayrımı:** [Caddyfile](file:///c:/Users/Kerem/Desktop/SesProgrami/deploy/Caddyfile) HSTS, `nosniff`, `DENY`, `no-referrer` ve `-Server` ekler; [setup-vps.sh](file:///c:/Users/Kerem/Desktop/SesProgrami/deploy/setup-vps.sh) Caddy'ye yalnızca `/etc/qoro/caddy.env` (`QORO_SERVER_SECRET` hariç) dosyasını verir, `QORO_DOMAIN` için hostname doğrulaması yapar ve `source` yerine `awk` kullanır.
- **CI/CD Token & Enjeksiyon Koruması:** [ci-precheck.yml](file:///c:/Users/Kerem/Desktop/SesProgrami/.github/workflows/ci-precheck.yml), [build-mobile.yml](file:///c:/Users/Kerem/Desktop/SesProgrami/.github/workflows/build-mobile.yml) ve [security-scan.yml](file:///c:/Users/Kerem/Desktop/SesProgrami/.github/workflows/security-scan.yml) dosyalarına en düşük `permissions: contents: read` izni verildi; `build-mobile.yml` içindeki kullanıcı/tag değişkenleri `env:` üzerinden güvenli geçirildi.

---

## 4. `mobsfscan` Bilgilendirme (`INFO`) Notlarının Değerlendirmesi

Son taramada **0 ERROR / 0 WARNING** alınmış, yalnızca 6 adet isteğe bağlı sertleştirme notu (`INFO`) raporlanmıştır:
- `android_root_detection` / `android_safetynet`: Oyun topluluğunda root/özel ROM kullanan oyuncuların veya Play Store dışı SideStore/APK kullanıcılarının engellenmemesi için kasıtlı olarak eklenmedi; güvenlik modelimiz cihaz bütünlüğüne değil sunucu `QORO_SERVER_SECRET`, oda PIN'i ve oturum başı `ChaCha20-Poly1305` anahtarlarına dayanır.
- `android_ssl_pinning` / `android_certificate_transparency`: Self-hosted VPS'lerde Caddy Let's Encrypt 90 günde bir sertifika yenilediği için sabit yaprak sertifika pinleme bağlantıyı bozabilir.
- `android_prevent_screenshot` / `android_tapjacking`: Oturum sırasında oyun içi yüzer PTT balonu (`FloatingPttService`) ve normal ekran paylaşımı kullanıldığı için kasıtlı olarak kısıtlanmadı.

---

## 5. Doğrulama Komutları ve Derlenmiş APK/IPA MobSF Analizi

Yerel makinede tüm kontrolleri tekrar çalıştırmak için:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\security-audit.ps1
cargo test --workspace
```

GitHub Actions (`build-mobile.yml`) üzerinden `Qoro.apk` ve `Qoro.ipa` üretilip indirildiğinde tam ikili dosya (binary) OWASP MASVS denetimi için:

```bash
docker run -it --rm -p 8000:8000 opensecurity/mobile-security-framework-mobsf:latest
# Ardından tarayıcıdan http://127.0.0.1:8000 adresine Qoro-release.apk ve Qoro.ipa yükleyin.
```
