# Ada

Windows için ekranın üstünde duran, saat, hava durumu, müzik ve bildirimleri gösteren küçük bir "ada". Fareyle üstüne gelince açılır, sayfalar arasında tekerlekle gezilir. İstersen yüzen bir **kapsül**, istersen ekranın üst kenarına yapışan bir **çentik** olarak kullanabilirsin.

> **Beta (v0.1).** Şimdilik yalnızca geliştiricinin bilgisayarında denendi. Hata bulursan [Issues](../../issues) bölümüne yaz.

<!-- Buraya kısa bir demo ekle (docs/demo.gif), sonra aşağıdaki satırı aç: -->
<!-- ![Demo](docs/demo.gif) -->

## Özellikler

- **Saat ve hava durumu:** Konumunu kendisi bulur, hava durumunu MGM'den (Meteoroloji Genel Müdürlüğü) alır, MGM'ye ulaşılamazsa Open-Meteo'yu kullanır. Konum ve hava durumu varsayılan olarak 15 dakikada bir yenilenir, süre ayarlardan değiştirilebilir.
- **Müzik:** Windows'un medya oturumunu izler (Spotify, tarayıcı vb.). Şarkı adı, sanatçı, albüm kapağı ve önceki/oynat/sonraki düğmeleri vardır. Albüm kapağının rengi adanın arka planına yansıtılabilir.
- **Bildirimler:** Windows bildirimlerini başlık, mesaj ve uygulama logosuyla gösterir.
- **Şarj animasyonu:** Şarj takılınca kısa bir animasyon oynar.
- **Sistem durumu:** İşlemci, bellek, disk ve ağ kullanımı.
- **Uygulama kısayolları:** Başlat menüsünden ya da dosya seçerek ekle, bir tıkla aç.
- **Pomodoro ve hızlı notlar**, **pano geçmişi** ve **ses karıştırıcı** sekmeleri.
- **Tam ekranda otomatik gizlenme** (oyun ve video için).
- **Ayarlar uygulaması:** Değişiklikler kaydedilir ve ada çalışırken 1-2 saniyede uygulanır, yeniden başlatmak gerekmez.

## Kullanım

- **Aç/kapa:** Farenin imlecini adanın üstüne getirince açılır, çekince küçülür.
- **Sayfalar:** Açıkken fare tekerleğini çevir ya da alttaki noktalara tıkla.
- **Taşıma:** Adayı sürükleyerek taşıyabilirsin.
- **Menü:** Adaya sağ tıkla (Ayarlar, konumu sıfırla, çıkış).

## Gereksinimler

- Windows 10 veya 11
- Python 3.10 veya üstü (3.14 ile denendi)

## Kurulum

```powershell
git clone https://github.com/keremfrt12-stack/kapsul-ada.git
cd kapsul-ada
python -m venv .venv
.venv\Scripts\activate
pip install -r requirements.txt
```

## Çalıştırma

```powershell
python island_qt.py
```

Konsol penceresi açılmasın istersen `pythonw island_qt.py` kullan.

Ayarlara adanın üstüne **sağ tık > Ayarlar…** ile ulaşırsın. Doğrudan açmak için `python ada_ayarlari.py`.

### Konum izni (otomatik konum için)

Windows'un konumunu kullanabilmesi için **Ayarlar > Gizlilik ve güvenlik > Konum** bölümünde şunlar açık olmalı:

- Konum hizmetleri
- Uygulamaların konumunuza erişmesine izin verin
- **Masaüstü uygulamalarının konumunuza erişmesine izin verin** (Python bu gruba girer)

İzin vermek istemezsen ya da konum yanlış çıkarsa Ayarlar > Hava durumu'ndan il ve ilçeyi elle yazabilirsin.

### Arka plan resmi

Telif sorunu olmasın diye depoda arka plan resmi yok. Ayarlar > Görünüm'den kendi resmini seçebilirsin. Resim seçmezsen ada düz siyah görünür.

## Sorun giderme

- **Konum yanlış ya da "(IP)" yazıyor:** Windows konum izni verilmemiş demektir, yukarıdaki konum iznine bak ya da konumu elle yaz.
- **Ayarlar penceresi açılmıyor:** `python ada_ayarlari.py` ile terminalde çalıştır, hata varsa orada görünür.
- **Ada hiç açılmıyor:** `pip install -r requirements.txt` komutunu sanal ortam etkinken çalıştırdığından emin ol.

## Dosyalar

| Dosya | Ne işe yarar |
| --- | --- |
| `island_qt.py` | Ada (ana uygulama) |
| `ada_ayarlari.py` | Ayarlar uygulaması |
| `requirements.txt` | Gerekli paketler |

Ayarların tutulduğu `ada_ayar.json`, `notlar.json` ve `kisayollar.json` dosyaları kullanırken oluşur ve yalnızca senin bilgisayarında kalır.

## Veri kaynakları ve gizlilik

Uygulamanın kendi sunucusu yoktur. Çalışırken şu dış servislere istek atar:

| Servis | Ne için | Gönderilen |
| --- | --- | --- |
| MGM (`servis.mgm.gov.tr`) | Hava durumu | İl ve ilçe adı |
| Open-Meteo | MGM çalışmazsa yedek hava durumu | Koordinat |
| OpenStreetMap Nominatim | Koordinattan il/ilçe adını bulmak | Koordinat |
| ipwho.is | Windows konumu alınamazsa yaklaşık konum | IP adresin |

Konumu elle verirsen (Ayarlar > Hava durumu > Elle) konum bulma servisleri kullanılmaz.

## Bilinen kısıtlar

- Yalnızca Windows'ta çalışır (Windows'un medya, bildirim ve konum servislerini kullanır).
- MGM'nin kullandığımız web servisi resmi olarak belgelenmiş bir API değildir. MGM adresi ya da yanıt biçimini değiştirirse hava durumu bozulabilir, bu durumda Open-Meteo yedeği devreye girer. Bu proje MGM ile bağlantılı değildir ve MGM tarafından onaylanmamıştır.
- IP ile bulunan konum şehir düzeyinde yanlış çıkabilir.
- Windows, bildirimlerin içindeki resimleri (ör. kişi fotoğrafları) uygulamalara vermez. Bildirimde yalnızca başlık, mesaj ve uygulama logosu görünür.
- Kod şimdilik tek dosyada; ileride bölünecek.

## Katkı

Hata bildirimi, öneri ve çekme isteği (pull request) memnuniyetle karşılanır.

## Lisans

[MIT](LICENSE)
