// dlltool yerine: rustc'nin raw-dylib içe aktarma kitaplıklarını (windows-link kullanan paketler)
// rust-lld ile üretir. Rust'un kendi mingw araçlarında dlltool'un istediği `as` yok.
// Derleme: araclar/dlltool.cmd (cargo, .cargo/config.toml üzerinden çağırır).
use std::process::{exit, Command};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let val = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let (Some(def), Some(out), Some(dll)) = (val("-d"), val("-l"), val("-D")) else {
        eprintln!("dlltool (rust-lld): -d, -l ve -D gerekli");
        exit(1);
    };
    // rust-lld bu programın yanında: rustlib/<hedef>/bin
    let home = std::env::var("RUSTUP_HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| {
        std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join(".rustup")
    });
    let lld = home.join(r"toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\rust-lld.exe");
    // rustc'nin .def dosyasında LIBRARY satırı yok (adı -D ile verir): yoksa içe aktarmalar adsız kalır
    let mut d = std::fs::read_to_string(&def).unwrap_or_default();
    if !d.trim_start().to_ascii_uppercase().starts_with("LIBRARY") {
        d = format!("LIBRARY \"{dll}\"\n{d}");
    }
    let def = format!("{out}.def");
    if std::fs::write(&def, d).is_err() {
        exit(1);
    }
    let st = Command::new(lld)
        .args(["-flavor", "link", "-lib", &format!("-def:{def}"), &format!("-out:{out}"), "-machine:x64"])
        .status();
    exit(match st {
        Ok(s) if s.success() => 0,
        _ => 1,
    });
}
