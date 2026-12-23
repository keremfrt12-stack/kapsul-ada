// Derleme betiği: Slint arayüzü + exe simgesi.
// Araç zincirinde kaynak derleyici (windres/rc) yok: simge kaynağı (.rsrc bölümlü küçük bir COFF
// nesnesi) burada elle yazılır ve bağlayıcıya verilir.
use std::path::PathBuf;

fn main() {
    let cfg = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/ayarlar.slint", cfg).unwrap();

    let ico_yolu = PathBuf::from("../DinamikAda.ico");
    println!("cargo:rerun-if-changed=../DinamikAda.ico");
    let ico = std::fs::read(&ico_yolu).expect("DinamikAda.ico okunamadı");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("simge.o");
    std::fs::write(&out, simge_nesnesi(&ico)).unwrap();
    println!("cargo:rustc-link-arg={}", out.display());
}

fn u16le(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// .ico dosyasından RT_ICON + RT_GROUP_ICON kaynakları (kimlik 1, dil 0) içeren x64 COFF nesnesi.
fn simge_nesnesi(ico: &[u8]) -> Vec<u8> {
    let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    // simge görüntüleri ve grup kaydı
    let mut resimler: Vec<&[u8]> = Vec::new();
    let mut grup = Vec::new();
    u16le(&mut grup, 0);
    u16le(&mut grup, 1);
    u16le(&mut grup, n as u16);
    for i in 0..n {
        let e = &ico[6 + i * 16..6 + i * 16 + 16];
        let boy = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as usize;
        let ofs = u32::from_le_bytes([e[12], e[13], e[14], e[15]]) as usize;
        resimler.push(&ico[ofs..ofs + boy]);
        grup.extend_from_slice(&e[0..12]); // genişlik, yükseklik, renk, ayrılmış, düzlem, bit, boyut
        u16le(&mut grup, (i + 1) as u16);
    }
    // kaynak ağacı: kök -> tür (3 ICON, 14 GROUP_ICON) -> kimlik -> dil -> veri
    let dizin = |v: &mut Vec<u8>, girdiler: &[(u32, u32)]| {
        u32le(v, 0);
        u32le(v, 0);
        u16le(v, 0);
        u16le(v, 0);
        u16le(v, 0);
        u16le(v, girdiler.len() as u16);
        for &(id, ofs) in girdiler {
            u32le(v, id);
            u32le(v, ofs);
        }
    };
    const ALT: u32 = 0x8000_0000;
    let dizin_boy = |k: usize| 16 + 8 * k;
    // yerleşim (bayt konumları)
    let kok = 0;
    let t_icon = kok + dizin_boy(2);
    let t_grup = t_icon + dizin_boy(n);
    let icon_dil0 = t_grup + dizin_boy(1);
    let grup_dil = icon_dil0 + n * dizin_boy(1);
    let veri_girdi0 = grup_dil + dizin_boy(1);
    let veri0 = (veri_girdi0 + (n + 1) * 16 + 7) & !7;
    let mut konumlar = Vec::new();
    let mut p = veri0;
    for r in resimler.iter().map(|r| r.len()).chain(std::iter::once(grup.len())) {
        konumlar.push(p);
        p = (p + r + 7) & !7;
    }
    let mut v = Vec::new();
    dizin(&mut v, &[(3, ALT | t_icon as u32), (14, ALT | t_grup as u32)]);
    let icon_girdi: Vec<(u32, u32)> = (0..n).map(|i| ((i + 1) as u32, ALT | (icon_dil0 + i * dizin_boy(1)) as u32)).collect();
    dizin(&mut v, &icon_girdi);
    dizin(&mut v, &[(1, ALT | grup_dil as u32)]);
    for i in 0..n {
        dizin(&mut v, &[(0, (veri_girdi0 + i * 16) as u32)]);
    }
    dizin(&mut v, &[(0, (veri_girdi0 + n * 16) as u32)]);
    let mut yer_degis = Vec::new(); // veri girdilerindeki RVA alanları
    let boylar: Vec<usize> = resimler.iter().map(|r| r.len()).chain(std::iter::once(grup.len())).collect();
    for (i, &b) in boylar.iter().enumerate() {
        yer_degis.push(v.len() as u32);
        u32le(&mut v, konumlar[i] as u32);
        u32le(&mut v, b as u32);
        u32le(&mut v, 0);
        u32le(&mut v, 0);
    }
    for (i, r) in resimler.iter().copied().chain(std::iter::once(grup.as_slice())).enumerate() {
        v.resize(konumlar[i], 0);
        v.extend_from_slice(r);
    }
    v.resize((v.len() + 7) & !7, 0);

    // COFF: başlık + tek bölüm + veri + yer değiştirmeler + sembol tablosu
    let veri_ofs = 20 + 40;
    let reloc_ofs = veri_ofs + v.len();
    let sym_ofs = reloc_ofs + yer_degis.len() * 10;
    let mut o = Vec::new();
    u16le(&mut o, 0x8664);
    u16le(&mut o, 1);
    u32le(&mut o, 0);
    u32le(&mut o, sym_ofs as u32);
    u32le(&mut o, 1);
    u16le(&mut o, 0);
    u16le(&mut o, 0);
    o.extend_from_slice(b".rsrc\0\0\0");
    u32le(&mut o, 0);
    u32le(&mut o, 0);
    u32le(&mut o, v.len() as u32);
    u32le(&mut o, veri_ofs as u32);
    u32le(&mut o, reloc_ofs as u32);
    u32le(&mut o, 0);
    u16le(&mut o, yer_degis.len() as u16);
    u16le(&mut o, 0);
    u32le(&mut o, 0x4000_0040); // başlatılmış veri, okunur
    o.extend_from_slice(&v);
    for r in yer_degis {
        u32le(&mut o, r);
        u32le(&mut o, 0); // sembol 0: .rsrc
        u16le(&mut o, 3); // IMAGE_REL_AMD64_ADDR32NB
    }
    o.extend_from_slice(b".rsrc\0\0\0");
    u32le(&mut o, 0);
    u16le(&mut o, 1);
    u16le(&mut o, 0);
    o.push(3); // statik
    o.push(0);
    u32le(&mut o, 4); // boş dizge tablosu
    o
}
