# Qoro iOS (SideStore) Ücretsiz Kurulum ve Otomatik Yenileme Rehberi

Mac ve yıllık 99 USD'lik Apple Developer hesabı olmadan, **GitHub Actions** tarafından üretilen imzasız `Qoro.ipa` paketini arkadaşının iPhone'una ücretsiz kurma ve haftalık otomatik yenileme rehberidir.

---

## Gereksinimler (Sadece İlk Kurulum İçin 1 Kez)
- Arkadaşının iPhone'u (iOS 16+) + şarj/veri kablosu
- Tek seferlik kurulum için Windows PC (iTunes + iCloud — Microsoft Store'dan değil Apple'ın klasik `.exe` kurulumları)
- Ücretsiz bir Apple ID (ikincil bir Apple ID de açılabilir)

---

## Adım 1 — İlk Gün Windows PC'den SideStore Kurulumu (Sadece 1 Kez)

1. SideStore'un resmi kurulum rehberinden (`sidestore.io`) **AltServer** + **SideStore.ipa** dosyalarını indir ve arkadaşının iPhone'unu kabloyla PC'ye bağla.
2. AltServer üzerinden arkadaşının Apple ID'siyle **SideStore**'u iPhone'a yükle.
3. iPhone'da:
   - **Ayarlar → Genel → VPN ve Aygıt Yönetimi** → Apple ID sertifikasına **Güven** ver.
   - **Ayarlar → Gizlilik ve Güvenlik → Geliştirici Modu**'nu aç (iPhone yeniden başlar).
4. SideStore yönergelerine göre yerel tünel uygulamasını (**StosVPN** veya güncel SideStore tünel aracı) App Store'dan ücretsiz indirip ilk eşleştirmeyi tamamla.
   > Artık Windows PC'ye bir daha ihtiyacın kalmayacak!

---

## Adım 2 — Gizli VPS Kaynağını Ekleme ve Qoro Kurulumu

VPS kurulumu bittiğinde terminalde sana özel gizli bir **SideStore URL** çıktısı verilir:
`https://<domain>/<32-karakter-gizli-token>/apps.json`

1. GitHub Actions (`build-mobile` workflow) üzerinden derlenen `Qoro.ipa` dosyasını VPS'deki `/var/www/qoro-sidestore/Qoro.ipa` konumuna yükle ve `apps.json` sürüm kaydını güncelle.
2. Arkadaşının iPhone'unda **SideStore → Sources → +** dokun ve gizli `apps.json` URL'sini yapıştır.
3. **Qoro** uygulamasını listeden bulup **Free / Get** butonuna bas. SideStore uygulamayı arkadaşının ücretsiz Apple ID'siyle imzalayıp yükleyecektir.
   - *(Alternatif Manuel Yol: İndirilen `Qoro.ipa` dosyasını iPhone'a Dosyalar uygulamasıyla atıp SideStore → **My Apps → +** içinden doğrudan seçerek de kurabilirsin.)*

---

## Adım 3 — 7 Günde Bir PC'siz Otomatik Yenileme (iOS Kestirmeler)

Ücretsiz Apple ID imzası **7 gün** geçerlidir (yenilenmezse uygulama açılmaz ama veriler silinmez). PC bağlamadan **Wi-Fi üzerinden 10 saniyede** otomatik yenilemek için:

1. iPhone'da **Kestirmeler (Shortcuts) → Otomasyon → +** yoluna git.
2. Tetikleyici olarak **Saat (örn. Her Pazar 04:00)** veya **Şarja Takıldığında** (haftalık kontrol) seç, **Hemen Çalıştır** seçeneğini aç.
3. Eylemler olarak sırasıyla:
   - Tünel uygulamasını bağla (**StosVPN / SideStore VPN Connect**)
   - **SideStore → Refresh All Apps** eylemini ekle.
4. Artık iPhone Wi-Fi'a bağlıyken her hafta kendi kendine imzayı tazeler; oyun ortasında asla süre dolmaz.

---

## Güncelleme Geldiğinde
GitHub Actions'tan yeni `Qoro.ipa` çıktığında yalnızca VPS'deki `Qoro.ipa` ve `apps.json`'ı güncellemen yeterlidir; arkadaşın SideStore içinden **Update** diyerek tek tıkla günceller.
