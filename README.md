# Dinamik Ada

Windows için ekranın üstünde duran, saat, hava durumu, müzik, bildirimler ve hızlı ayarları gösteren buzlu cam görünümlü bir "ada"; altta aynı camdan yüzen bir **görev çubuğu**; masaüstünde de büyük bir **saat**. Ada fareyle üstüne gelince açılır, sayfalar arasında üstteki sekmelerle ya da tekerlekle gezilir. İstersen yüzen bir **kapsül**, istersen ekranın üst kenarına yapışan bir **çentik** olarak kullanabilirsin.

> **v1.1.** Hata bulursan ya da bir öneri olursa [Issues](../../issues) bölümüne yaz.

<!-- Buraya kısa bir demo ekle (docs/demo.gif), sonra aşağıdaki satırı aç: -->
<!-- ![Demo](docs/demo.gif) -->

## Özellikler

- **Saat ve hava durumu:** Konumunu kendisi bulur, hava durumunu MGM'den (Meteoroloji Genel Müdürlüğü) alır, MGM'ye ulaşılamazsa Open-Meteo'yu kullanır. Konum ve hava durumu varsayılan olarak 15 dakikada bir yenilenir, süre ayarlardan değiştirilebilir.
- **Müzik:** Windows'un medya oturumunu izler (Spotify, tarayıcı vb.). Büyük albüm kapağı, şarkı adı, sanatçı, önceki/oynat/sonraki düğmeleri ve tıklayınca şarkıda ileri-geri saran dalgalı ilerleme çizgisi vardır. Albüm kapağının rengi adanın camına yansıtılabilir.
- **Görev çubuğu:** Ekranın altında yüzen, adayla aynı camdan görev çubuğu. Sabitlenen ve açık uygulamalar (Microsoft Store uygulamaları kendi logolarıyla), çalan şarkı, ağ, ses, pil (yüzde ve şarj durumu) ve saat. İlk açılışta Windows görev çubuğuna sabitlediğin uygulamaları aynı sırayla alır; Ayarlar'dan uygulama ekleyip çıkarabilir, sürükleyerek sıralayabilirsin. Saatin yanındaki ⌃ düğmesi Windows'un gizli simgeler panelini (WhatsApp, güvenlik vb.) açar. Simgelerin üstüne gelince kısa açıklamalar çıkar; internet kesilince ağ simgesi bunu gösterir. Bir uygulama tam ekran ya da büyütülmüşken aşağı kayar, fareyi ekranın en altına götürünce geri gelir. İstersen Windows'un kendi görev çubuğunu gizler; uygulama kapanınca geri getirir.
- **Hızlı ayarlar:** Parlaklık ve ses kaydırıcıları; Wi-Fi, Bluetooth ve güç modu düğmeleri; ekran alıntısı ve kilitleme. Wi-Fi'ye dokununca çevredeki ağlar adanın içinde listelenir, şifreli ağın şifresi yine adanın altındaki küçük kutuya yazılır. Bluetooth'ta eşleşmiş cihazlar görünür; kulaklık ve hoparlör tek tıkla bağlanır ya da ayrılır. Görev çubuğunda ağ, ses ya da pil simgesine tıklayınca da açılır.
- **Bildirimler:** Windows bildirimlerini başlık, mesaj ve uygulama logosuyla gösterir. Bildirime tıklayınca o uygulama açılır. Görev çubuğunda saate tıklayınca **bildirim geçmişi** açılır; tek tek ya da hepsini birden temizleyebilirsin.
- **Başlat simgesi:** Görev çubuğundaki Başlat düğmesi için Windows 11, 10, 7, Vista ya da XP logosu ya da adanın kendi ızgarası; Ayarlar > Görev çubuğu'ndan önizlemeyle seçilir.
- **Açılış selamlaması:** Uygulama açılınca ada genişler, içinde el yazısıyla "hoşgeldin" yazılır, sonra normal haline döner. Fareyi üstüne getirince hemen biter; Ayarlar > Görünüm'den kapatılabilir.
- **Masaüstü saati:** Duvar kâğıdının üstünde büyük saat, tarih ve hava durumu; istersen işlemci, bellek ve pil kartı. Sürükleyerek taşınır, Win+D ile de görünür kalır, boyutu ayarlanır.
- **Şarj animasyonu:** Şarj takılınca kısa bir animasyon oynar.
- **Sistem durumu:** İşlemci, bellek, disk ve ağ kullanımı.
- **Uygulama kısayolları:** Başlat menüsünden ya da dosya seçerek ekle, bir tıkla aç.
- **Pomodoro ve hızlı notlar**, **pano geçmişi** ve **ses karıştırıcı** sekmeleri.
- **Tam ekranda otomatik gizlenme** (oyun ve video için).
- **Ayarlar uygulaması:** Değişiklikler kaydedilir ve ada çalışırken 1-2 saniyede uygulanır, yeniden başlatmak gerekmez. Cam koyuluğu, şekil, köşe yuvarlaklığı ve albüm rengi canlı önizlemeyle ayarlanır; üstteki arama kutusu istediğin ayarı bulur.
- **İlk açılış:** Kısa bir karşılama ekranı Windows ile başlama, görev çubuğu ve ada şeklini sorar.
- **Windows açılınca başlat:** İstersen bilgisayar açıldığında ada ve görev çubuğu kendiliğinden gelir. Görev Zamanlayıcı ile oturum açılır açılmaz başlar, Windows'un başlangıç gecikmesini beklemez.
- **Hızlı ve hafif:** Görev çubuğu Rust ile yazıldı; bilgisayar açılır açılmaz, Python yüklenmeyi beklemeden çizilir. Ada da aynı anda kayıtlı görüntüsüyle gelir, içeriği Python hazır olunca dolar. Boştayken işlemci kullanımı birkaç yüzdeyi geçmez.

## Kullanım

- **Aç/kapa:** Farenin imlecini adanın üstüne getirince açılır, çekince küçülür.
- **Sayfalar:** Açıkken üstteki sekme simgelerine tıkla ya da fare tekerleğini çevir. Sağdaki dişli ayarları açar.
- **Taşıma:** Adayı sürükleyerek taşıyabilirsin.
- **Menü:** Adaya sağ tıkla (Ayarlar, konumu sıfırla, çıkış).
- **Görev çubuğu:** Uygulama simgesine tıklayınca öne gelir ya da küçülür; sağ tıkla sabitle, yeni pencere aç ya da kapat. Çubuğun boş yerine sağ tıkla: ayarlar, Görev Yöneticisi, kapat.

## Hazır sürümü kurma (Python gerekmez)

1. [Releases](../../releases) bölümünden son `DinamikAda-*.zip` dosyasını indir.
2. Zip'i kalıcı bir klasöre çıkar (ör. `Belgeler\DinamikAda`). Klasörü sonradan taşırsan "Windows açılınca başlat" ayarını kapatıp yeniden aç.
3. `DinamikAda.exe` dosyasını çalıştır.

Exe imzalı olmadığı için Windows ilk açılışta "Windows bilgisayarınızı korudu" uyarısı gösterebilir: **Ek bilgi > Yine de çalıştır**.

> **Windows görev çubuğu hakkında:** Ayarlar > Görev çubuğu'nda "Windows görev çubuğunu gizle" açıksa Windows'un kendi çubuğu gizlenir. Uygulamayı **Ayarlar > Genel > Kapat** ile ya da görev çubuğuna sağ tıklayıp kapatırsan geri gelir. Uygulama çökerse Windows çubuğu bir sonraki açılışta ya da Windows Gezgini yeniden başlayınca geri gelir.

## Kaynaktan çalıştırma

Gereksinimler:

- Windows 10 veya 11 (cam görünüm Windows 11'de daha iyi görünür)
- Python 3.10 veya üstü (3.14 ile denendi)

### Kurulum

```powershell
git clone https://github.com/keremfrt12-stack/kapsul-ada.git
cd kapsul-ada
python -m venv .venv
.venv\Scripts\activate
pip install -r requirements.txt
```

### Çalıştırma

```powershell
python dinamik_ada.py
```

Konsol penceresi açılmasın istersen `pythonw dinamik_ada.py` kullan. Yalnızca adayı çalıştırmak için `python island_qt.py`, yalnızca görev çubuğu için `python gorev_cubugu.py`.

Ayarlara adadaki dişliden ya da **sağ tık > Ayarlar…** ile ulaşırsın. Doğrudan açmak için `python dinamik_ada.py --ayarlar`.

### Exe derleme

```powershell
pip install pyinstaller
python derle.py
```

Görev çubuğu için [Rust](https://rustup.rs) da gerekir (`stable-x86_64-pc-windows-gnu`). Çıktı `uygulama\DinamikAda` klasörüne `DinamikAda.exe` ve `DinamikAdaCubuk.exe` olarak yazılır. Betik çalışan uygulamayı düzgünce kapatır, yalnızca program dosyalarını değiştirir (ayar ve notlara dokunmaz) ve yeniden başlatır.

### Konum izni (otomatik konum için)

Windows'un konumunu kullanabilmesi için **Ayarlar > Gizlilik ve güvenlik > Konum** bölümünde şunlar açık olmalı:

- Konum hizmetleri
- Uygulamaların konumunuza erişmesine izin verin
- **Masaüstü uygulamalarının konumunuza erişmesine izin verin** (Python bu gruba girer)

İzin vermek istemezsen ya da konum yanlış çıkarsa Ayarlar > Hava durumu'ndan il ve ilçeyi elle yazabilirsin.

## Sorun giderme

- **Konum yanlış ya da "(IP)" yazıyor:** Windows konum izni verilmemiş demektir, yukarıdaki konum iznine bak ya da konumu elle yaz.
- **Ayarlar penceresi açılmıyor:** `python dinamik_ada.py --ayarlar` ile terminalde çalıştır, hata varsa orada görünür.
- **Ada hiç açılmıyor:** `pip install -r requirements.txt` komutunu sanal ortam etkinken çalıştırdığından emin ol. Exe kullanıyorsan hatalar exe'nin yanındaki `dinamik_ada.log` dosyasına yazılır.
- **Windows görev çubuğu geri gelmedi:** Ayarlar > Görev çubuğu'nda "Windows görev çubuğunu gizle"yi kapat ya da Görev Yöneticisi'nden Windows Gezgini'ni yeniden başlat.

## Dosyalar

| Dosya | Ne işe yarar |
| --- | --- |
| `dinamik_ada.py` | Başlatıcı: adayı açar, Rust görev çubuğuyla haberleşir, `--ayarlar` ile ayarları |
| `island_qt.py` | Ada (hızlı ayarlar, bildirim geçmişi dahil) |
| `gorev_rs/` | Görev çubuğu (Rust): `DinamikAdaCubuk.exe` |
| `gorev_cubugu.py` | Eski Python görev çubuğu (kaynaktan çalıştırırken kullanılır) |
| `ada_masaustu.py` | Masaüstü saati ve bileşenleri |
| `ada_karsilama.py` | İlk açılış karşılama ekranı |
| `ada_merhaba.py`, `ada_hosgeldin.png` | Açılış selamlaması ("hoşgeldin" el yazısı) |
| `ada_logolar.py` | Başlat düğmesi logoları |
| `ada_ayarlari.py` | Ayarlar uygulaması |
| `ada_tema.py` | Ortak renkler, yazı tipleri, simgeler ve cam çizimi |
| `derle.py` | Exe derleme betiği |
| `DinamikAda.ico`, `DinamikAda.png` | Uygulama simgesi |
| `requirements.txt` | Gerekli paketler |

Ayarların tutulduğu `ada_ayar.json`, `notlar.json`, `kisayollar.json` ve `gorev_sabit.json` dosyaları kullanırken oluşur ve yalnızca senin bilgisayarında kalır. "Windows açılınca başlat" yalnızca exe sürümünde çalışır ve kullanıcının başlangıç listesine (`HKCU\...\Run`) bir satır ekler; ayarı kapatınca silinir.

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
- Gerçek bulanıklık (akrilik) Qt'nin yarı saydam pencerelerinde siyah görüntüye yol açtığı için cam, yarı saydam koyu bir tonla çizilir; arkası bulanık değildir. Yoğun içerikte okunurluk için Ayarlar > Görünüm > Cam koyuluğu'nu artırabilirsin.
- Görev çubuğu şimdilik yalnızca ana ekranda çalışır.

## Katkı

Hata bildirimi, öneri ve çekme isteği (pull request) memnuniyetle karşılanır.

## Lisans

[MIT](LICENSE)
