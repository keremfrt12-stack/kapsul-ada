# Dinamik Ada

Windows için ekranın üstünde duran, saat, hava durumu, müzik, bildirimler ve hızlı ayarları gösteren buzlu cam görünümlü bir "ada"; altta aynı camdan yüzen bir **görev çubuğu**; masaüstünde de büyük bir **saat**. Ada fareyle üstüne gelince açılır, sayfalar arasında üstteki sekmelerle ya da tekerlekle gezilir. İstersen yüzen bir **kapsül**, istersen ekranın üst kenarına yapışan bir **çentik** olarak kullanabilirsin.

> **v2.1.** Uygulamanın tamamı artık Rust: tek dosya, kendini kurar, Python gerekmez. Hata bulursan ya da bir öneri olursa [Issues](../../issues) bölümüne yaz.

<!-- Buraya kısa bir demo ekle (docs/demo.gif), sonra aşağıdaki satırı aç: -->
<!-- ![Demo](docs/demo.gif) -->

## Özellikler

- **Saat ve hava durumu:** Konumunu kendisi bulur, hava durumunu MGM'den (Meteoroloji Genel Müdürlüğü) alır, MGM'ye ulaşılamazsa Open-Meteo'yu kullanır. Konum ve hava durumu varsayılan olarak 15 dakikada bir yenilenir, süre ayarlardan değiştirilebilir.
- **Müzik:** Windows'un medya oturumunu izler (Spotify, tarayıcı vb.). Büyük albüm kapağı, şarkı adı, sanatçı, önceki/oynat/sonraki düğmeleri ve tıklayınca şarkıda ileri-geri saran dalgalı ilerleme çizgisi vardır. Albüm kapağının rengi adanın camına yansıtılabilir.
- **Görev çubuğu:** Ekranın altında yüzen, adayla aynı camdan görev çubuğu. Sabitlenen ve açık uygulamalar (Microsoft Store uygulamaları kendi logolarıyla), çalan şarkı, ağ, ses, pil (yüzde ve şarj durumu) ve saat. İlk açılışta Windows görev çubuğuna sabitlediğin uygulamaları aynı sırayla alır; Ayarlar'dan uygulama ekleyip çıkarabilir, sırasını değiştirebilirsin. Saatin yanındaki ⌃ düğmesi Windows'un gizli simgeler panelini (WhatsApp, güvenlik vb.) açar. Simgelerin üstüne gelince kısa açıklamalar çıkar; internet kesilince ağ simgesi bunu gösterir. Bir uygulama tam ekran ya da büyütülmüşken aşağı kayar, fareyi ekranın en altına götürünce geri gelir. İstersen Windows'un kendi görev çubuğunu gizler; uygulama kapanınca geri getirir.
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
- **Windows açılınca başlat:** İstersen oturum açınca ada ve görev çubuğu kendiliğinden gelir.
- **Hızlı ve hafif:** Ada, görev çubuğu ve masaüstü saati tek bir Rust programıdır (yaklaşık 12 MB). Görev çubuğu açılışta kayıtlı görüntüsüyle hemen çizilir.

## Kullanım

- **Aç/kapa:** Farenin imlecini adanın üstüne getirince açılır, çekince küçülür.
- **Sayfalar:** Açıkken üstteki sekme simgelerine tıkla ya da fare tekerleğini çevir. Sağdaki dişli ayarları açar.
- **Taşıma:** Adayı sürükleyerek taşıyabilirsin.
- **Menü:** Adaya sağ tıkla (Ayarlar, konumu sıfırla, çıkış).
- **Görev çubuğu:** Uygulama simgesine tıklayınca öne gelir ya da küçülür; sağ tıkla sabitle, yeni pencere aç ya da kapat. Çubuğun boş yerine sağ tıkla: ayarlar, Görev Yöneticisi, kapat.

## Kurulum

1. [Releases](../../releases/latest) bölümünden `DinamikAda.exe` dosyasını indir ve çalıştır.
2. Açılan pencerede **Kur**'a bas. Yönetici izni gerekmez; program `%LOCALAPPDATA%\Programs\Dinamik Ada` klasörüne kurulur ve açılır.

Exe imzalı olmadığı için Windows ilk açılışta "Windows bilgisayarınızı korudu" uyarısı gösterebilir: **Ek bilgi > Yine de çalıştır**.

- **Güncelleme:** Yeni sürümün `DinamikAda.exe` dosyasını çalıştırıp **Güncelle**'ye bas. Ayarların, notların ve sabitlediğin uygulamalar korunur.
- **Kaldırma:** Windows **Ayarlar > Uygulamalar > Dinamik Ada > Kaldır**. Ayarlarını ve notlarını silmek isteyip istemediğin sorulur.
- **v1.1 ve öncesinden geçiş:** Eski sürüm açıkken yeni exe'yi çalıştırıp kur; ayarların yeni yere kopyalanır. Her şey yerindeyse eski klasörü sil, yoksa eski sürüm oturum açılışında yeniden başlayabilir.

> **Windows görev çubuğu hakkında:** Ayarlar > Görev çubuğu'nda "Windows görev çubuğunu gizle" açıksa Windows'un kendi çubuğu gizlenir. Uygulamayı **Ayarlar > Genel > Kapat** ile ya da görev çubuğuna sağ tıklayıp kapatırsan geri gelir. Uygulama çökerse Windows çubuğu bir sonraki açılışta ya da Windows Gezgini yeniden başlayınca geri gelir.

## Kaynaktan derleme

Gereksinimler: Windows 10 veya 11 (cam görünüm Windows 11'de daha iyi görünür), [Rust](https://rustup.rs) ve derleme betiği için Python 3 (ek paket gerekmez).

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu
git clone https://github.com/keremfrt12-stack/kapsul-ada.git
cd kapsul-ada
python derle.py
```

Çıktı `cikti\DinamikAda.exe` dosyasıdır. İlk derleme uzun sürebilir. Ayarlara adadaki dişliden ya da **sağ tık > Ayarlar…** ile ulaşırsın.

## Konum izni (otomatik konum için)

Windows'un konumunu kullanabilmesi için **Ayarlar > Gizlilik ve güvenlik > Konum** bölümünde şunlar açık olmalı:

- Konum hizmetleri
- Uygulamaların konumunuza erişmesine izin verin
- **Masaüstü uygulamalarının konumunuza erişmesine izin verin**

İzin vermek istemezsen ya da konum yanlış çıkarsa Ayarlar > Hava durumu'ndan il ve ilçeyi elle yazabilirsin.

## Sorun giderme

- **Konum yanlış ya da "(IP)" yazıyor:** Windows konum izni verilmemiş demektir, yukarıdaki konum iznine bak ya da konumu elle yaz.
- **Ada hiç açılmıyor:** Kurulum klasöründeki `gorev_rs.log` dosyasına bak; bir hata bildirirken bu dosyayı da ekleyebilirsin.
- **Windows görev çubuğu geri gelmedi:** Ayarlar > Görev çubuğu'nda "Windows görev çubuğunu gizle"yi kapat ya da Görev Yöneticisi'nden Windows Gezgini'ni yeniden başlat.

## Dosyalar

| Dosya | Ne işe yarar |
| --- | --- |
| `gorev_rs/src/main.rs` | Giriş noktası ve görev çubuğu |
| `gorev_rs/src/ada/` | Ada: sayfalar, müzik, hava durumu, bildirimler, çizim |
| `gorev_rs/src/masaustu.rs` | Masaüstü saati |
| `gorev_rs/src/ayarlar.rs`, `gorev_rs/ui/ayarlar.slint` | Ayarlar, karşılama, kurulum ve kaldırma pencereleri |
| `gorev_rs/src/kurulum.rs` | Kurulum, güncelleme ve kaldırma |
| `gorev_rs/src/logolar.rs` | Başlat düğmesi logoları |
| `gorev_rs/araclar/dlltool.rs` | Derlemede kullanılan küçük bağlayıcı yardımcısı |
| `ada_hosgeldin.png` | Açılış selamlaması ("hoşgeldin" el yazısı) |
| `derle.py` | Derleme betiği |
| `DinamikAda.ico`, `DinamikAda.png` | Uygulama simgesi |

Ayarların tutulduğu `ada_ayar.json`, `notlar.json`, `kisayollar.json` ve `gorev_sabit.json` dosyaları kurulum klasöründe durur ve yalnızca senin bilgisayarında kalır. "Windows açılınca başlat" kullanıcının başlangıç listesine (`HKCU\...\Run`) bir satır ekler; ayarı kapatınca silinir.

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
- Cam, yarı saydam koyu bir tonla çizilir; arkası bulanık değildir. Yoğun içerikte okunurluk için Ayarlar > Görünüm > Cam koyuluğu'nu artırabilirsin.
- Görev çubuğu şimdilik yalnızca ana ekranda çalışır.

## Katkı

Hata bildirimi, öneri ve çekme isteği (pull request) memnuniyetle karşılanır.

## Lisans

[MIT](LICENSE)

Ayarlar arayüzü [Slint](https://slint.dev) ile yapılmıştır.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
