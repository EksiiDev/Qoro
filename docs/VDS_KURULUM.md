# Qoro — Sıfırdan VDS Kiralama, Sunucu Kurulumu ve Telefonlara Yükleme Rehberi

Bu rehber; hiç sunucu deneyimin olmasa bile bir **VDS (Sanal Sunucu)** kiralayıp Qoro sunucusunu ayağa kaldırman, Android telefonuna ve arkadaşının iPhone'una uygulamayı kurup **sıfır çamurlaşmayla** oyuna girmen için tüm adımları sırayla anlatır.

---

## Adım 1 — Doğru VDS Özelliklerini Seç

Qoro ses paketlerini işlemeden doğrudan aktardığı için çok mütevazı bir VDS fazlasıyla yeterlidir; önemli olan **sanallaştırma tipi** ve **UDP portları**dır:

| Özellik | Önerilen Seçim | Neden Önemli? |
| :--- | :--- | :--- |
| **Lokasyon** | **İstanbul / Türkiye** (Türkiye'deysen) | Oyun içi ping gibi ses gecikmesini de **5–15 ms** aralığında tutar. |
| **Sanallaştırma** | **KVM** (OpenVZ / LXC alma) | Eski çekirdekli OpenVZ sistemlerde `ufw` ve modern ağ tamponları kısıtlı olabilir. |
| **CPU / RAM / Disk** | **1–2 vCPU · 1 GB RAM · 15–20 GB SSD** | `qoro-server` 5–8 kişide <%1 CPU ve ~10 MB RAM harcar (ilk derlemede 1 GB RAM rahat yeter). |
| **İşletim Sistemi** | **Ubuntu 24.04 LTS** veya **Debian 12** | `deploy/setup-vps.sh` betiği doğrudan bu sürümlerle uyumludur. |
| **Port / DDoS Koruması** | **`443/udp` ve `443/tcp` açık olmalı** | Bazı VDS panelleri varsayılan olarak tüm **UDP** trafiğini kapatır; paneldeki harici firewall'dan `443/udp`'ye izin vermeyi unutma. |

---

## Adım 2 — Alan Adı (Domain) ve DNS Ayarı

iPhone (`wss://`) ve Android istemcilerinin güvenli TLS sertifikasıyla bağlanabilmesi için bir alan adı veya alt alan adı gerekir (örn. `ses.seninalanadin.com`):

1. Alan adı panelinden (veya Cloudflare / Namecheap / GoDaddy vb.) VDS'in **IPv4 adresine** bir **`A` kaydı** oluştur:
   - **Ad / Host:** `ses` (tam adres `ses.seninalanadin.com` olur)
   - **Değer / Target:** `<VDS_IP_ADRESİN>`
2. **KRİTİK UYARI (Cloudflare Kullanıyorsan):**
   - Proxy durumunu **kesinlikle KAPALI ("DNS Only" / Gri Bulut)** yap!
   - Turuncu bulut (Proxy açık) UDP `443` trafiğini geçirmez ve Qoro yalnızca TCP yedeğine düşer.

---

## Adım 3 — VDS'e Bağlan ve Sunucuyu Tek Komutla Kur

Bilgisayarından PowerShell / Terminal açıp VDS'ine SSH ile bağlan:

```bash
ssh root@<VDS_IP_ADRESİN>
```

Sırasıyla şu komutları çalıştır:

### 3.1. Git ve Rust kur (sadece ilk kez)
```bash
apt-get update && apt-get install -y git build-essential pkg-config
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source "$HOME/.cargo/env"
```

### 3.2. Qoro deposunu indir ve kurulum betiğini çalıştır
```bash
git clone https://github.com/EksiiDev/Qoro.git /opt/qoro
cd /opt/qoro
sudo QORO_DOMAIN=ses.seninalanadin.com bash deploy/setup-vps.sh
```

Kurulum 1–3 dakika içinde Caddy TLS sertifikasını alır, `ufw` güvenlik duvarını (`22/tcp`, `80/tcp`, `443/tcp`, `443/udp`) açar, `qoro-server`'ı derler ve terminalin en sonunda şu çıktıyı verir:

```text
Control URL (WSS): wss://ses.seninalanadin.com/ws
UDP Relay Port   : 443
Server Secret    : <24-byte-rastgele-anahtar>
Sample Invite    : qoro://join?host=ses.seninalanadin.com:443&secret=...
SideStore URL    : https://ses.seninalanadin.com/<32-karakter-gizli-token>/apps.json
```

> **`Server Secret`** ve **`SideStore URL`** satırlarını güvenli bir yere kopyala.

### 3.3. Sunucunun çalıştığını doğrula
```bash
systemctl status qoro-server caddy --no-pager
curl -fsS https://ses.seninalanadin.com/health
```
Beklenen yanıt: `{"service":"qoro-server","status":"ok"}`.

---

## Adım 4 — Telefonlara Uygulamayı Kurma

Public GitHub deposundaki **Releases** sayfasından (`https://github.com/EksiiDev/Qoro/releases`) en son `v*` sürümündeki şu dosyaları indir:
- `Qoro-android.apk` (Senin Android telefonun için)
- `Qoro.ipa` ve `apps.json` (Arkadaşının iPhone'u için)

### 4.1. Senin Android Telefonun
1. `Qoro-android.apk` dosyasını telefona indir ve aç ("Bilinmeyen kaynaklardan yükleme" izni isteyebilir, onayla).
2. İlk açılışta **Mikrofon**, **Yakındaki cihazlar (Bluetooth)** ve **Bildirim** izinlerini ver.
3. Uygulamada **Ses ve sistem → Arka plan pil koruması** satırına dokunup pil optimizasyonunu kapat (oyun arkada iken Android ses servisini kapatmasın).

### 4.2. Arkadaşının iPhone'u (Ücretsiz SideStore ile)
1. İndirdiğin `Qoro.ipa` dosyasını VDS üzerindeki `/var/www/qoro-sidestore/Qoro.ipa` konumuna yükle ve `apps.json` içindeki `downloadURL` alanına kendi `https://ses.seninalanadin.com/<gizli-token>/Qoro.ipa` adresini yaz (`chown caddy:caddy /var/www/qoro-sidestore/*`).
   - *(Veya en kolayı: `Qoro.ipa` dosyasını iPhone'daki **Dosyalar** uygulamasına gönderip doğrudan SideStore içinden `+` ile seç.)*
2. İlk kurulum ve haftalık PC'siz otomatik yenileme için **[SideStore Kurulum Rehberi](SIDESTORE_KURULUM.md)** adımlarını 1 kez tamamla.

---

## Adım 5 — İlk Ses Testi (PC ↔ Telefon veya İki Telefon)

1. Qoro'yu aç, **Oda Kur** sekmesinde:
   - **Görünen ad:** İsmin
   - **Sunucu adresi:** `ses.seninalanadin.com`
   - **Erişim anahtarı:** Kurulumda çıkan `QORO_SERVER_SECRET`
   - *(İsteğe bağlı)* 4–8 haneli **Oda PIN**
2. **Oda Kur ve Bağlan**'a dokun.
3. Oda ekranında üstteki **QR** veya **Kopyala** simgesinden davet linkini arkadaşına at. Arkadaşın linke dokunduğunda sunucu, anahtar ve oda kodu otomatik dolar.
4. Kulaklığın takılıyken alttaki ses yönlendirme satırında:
   - Senin **LE Audio** kulaklığında otomatik **`BT LE Audio (LC3)`** seçilir (hem kulaklık mikrofonu çalışır hem oyun sesi stereo kalır).
   - Arkadaşının iPhone'unda kulaklığa göre **`AirPods HD Mic + Stereo (iOS 26+)`** veya **`BT Stereo Oyun Modu`** seçilir (oyun sesi çamurlaşmaz).
5. Ekranın üstünde **`● 12 ms · UDP 443`** yazıyorsa her şey UDP üzerinden en düşük gecikmeyle çalışıyor demektir!

> **İsteğe Bağlı PC İle Hemen Test Etmek İstersen:**
> Telefonlar bağlanmadan önce Windows PC'nden `cargo run --release -p qoro-cli -- join --server ses.seninalanadin.com:443 --secret <SERVER_SECRET> --create --name PC` komutuyla tek başına odaya girip sunucunu test edebilirsin.
