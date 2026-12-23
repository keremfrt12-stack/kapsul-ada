# Dinamik Ada v2.1
"""Dinamik Ada'yı derler: cikti\\DinamikAda.exe (dağıtılacak tek dosya, çalıştırılınca kendini kurar).

Kullanım (bu klasörde):   python derle.py
Gerekenler: Rust (cargo, stable-x86_64-pc-windows-gnu).

Kendi bilgisayarını güncellemek için çıkan exe'yi çalıştır: çalışan uygulamayı kapatır, günceller ve
yeniden açar; ayarlara ve notlara dokunmaz.
"""
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def main():
    print("Derleniyor…")
    cargo = os.path.expanduser(os.path.join("~", ".cargo", "bin", "cargo.exe"))
    if not os.path.exists(cargo):
        sys.exit("Rust (cargo) bulunamadı.")
    rs = os.path.join(HERE, "gorev_rs")
    arac = os.path.expanduser(os.path.join("~", ".rustup", "toolchains", "stable-x86_64-pc-windows-gnu"))
    kitap = os.path.join(arac, "lib", "rustlib", "x86_64-pc-windows-gnu", "bin")
    if not os.path.isdir(kitap):
        sys.exit("Rust araç zinciri eksik: rustup toolchain install stable-x86_64-pc-windows-gnu")
    env = dict(os.environ)
    env["PATH"] = os.pathsep.join([os.path.dirname(cargo), os.path.join(kitap, "self-contained"), env.get("PATH", "")])
    env["RUSTUP_TOOLCHAIN"] = "stable-x86_64-pc-windows-gnu"
    # mingw araçlarında dlltool'un istediği `as` yok: içe aktarma kitaplıklarını ve bağlamayı rust-lld yapar
    dlltool = os.path.join(rs, "araclar", "dlltool.exe")
    if not os.path.exists(dlltool):
        if subprocess.run([os.path.join(arac, "bin", "rustc.exe"), "-O", os.path.join(rs, "araclar", "dlltool.rs"),
                           "-o", dlltool], env=env, cwd=rs).returncode != 0:
            sys.exit("dlltool derlenemedi.")
    env["CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"] = os.path.join(kitap, "rust-lld.exe").replace("\\", "/")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(["-C", "dlltool=" + dlltool.replace("\\", "/"), "-C", "linker-flavor=ld.lld"])
    if subprocess.run([cargo, "build", "--release", "-q"], cwd=rs, env=env).returncode != 0:
        sys.exit("Derleme başarısız.")
    built = os.path.join(rs, "target", "release", "gorev_rs.exe")
    # dağıtılacak tek dosya: çalıştırılınca kendini kurar (kişisel dosya içermez)
    os.makedirs(os.path.join(HERE, "cikti"), exist_ok=True)
    shutil.copy2(built, os.path.join(HERE, "cikti", "DinamikAda.exe"))
    print("Dağıtım:", os.path.join(HERE, "cikti", "DinamikAda.exe"))


if __name__ == "__main__":
    main()
