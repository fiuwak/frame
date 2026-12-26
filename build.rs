#[path = "src/icon.rs"]
mod icon;
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::PathBuf,
    process::Command,
};
fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=dist/ffmpeg.exe");
    println!("cargo:rerun-if-changed=src/icon.rs");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return Ok(());
    }
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let ico = dir.join("frame.ico");
    let mut file = File::create(&ico)?;
    let sizes = [16usize, 24, 32, 48, 64, 128, 256];
    file.write_all(&[0, 0, 1, 0, sizes.len() as u8, 0])?;
    let mut data = Vec::new();
    for n in sizes {
        let len = n * n * 4;
        let mask = n.div_ceil(32) * 4 * n;
        file.write_all(&[n as u8, n as u8, 0, 0, 1, 0, 32, 0])?;
        file.write_all(&((40 + len + mask) as u32).to_le_bytes())?;
        file.write_all(&((6 + sizes.len() * 16 + data.len()) as u32).to_le_bytes())?;
        for v in [40, n, 2 * n, 0x200001, 0, len, 0, 0, 0, 0] {
            data.extend((v as u32).to_le_bytes())
        }
        for row in icon::mark(n).chunks_exact(n * 4).rev() {
            data.extend_from_slice(row);
        }
        data.resize(data.len() + mask, 0);
    }
    file.write_all(&data)?;
    drop(file);
    fs::write(dir.join("frame.rc"), "1 ICON \"frame.ico\"\n")?;
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let (tool, args, name) = if msvc {
        ("rc", vec!["/foframe.res", "frame.rc"], "frame.res")
    } else {
        (
            "x86_64-w64-mingw32-windres",
            vec!["frame.rc", "-O", "coff", "-o", "icon.o"],
            "icon.o",
        )
    };
    assert!(
        Command::new(tool)
            .current_dir(&dir)
            .args(args)
            .status()?
            .success()
    );
    println!("cargo:rustc-link-arg={}", dir.join(name).display());
    let out = dir.join("engine.z");
    if let Ok(existing) = fs::read(&out) {
        let mut decoder = flate2::read::ZlibDecoder::new(existing.as_slice());
        let mut decoded = Vec::new();
        if io::copy(&mut decoder, &mut decoded).is_ok() && decoded == fs::read("dist/ffmpeg.exe")? {
            return Ok(());
        }
    }
    let mut dest = flate2::write::ZlibEncoder::new(File::create(out)?, flate2::Compression::new(6));
    io::copy(&mut File::open("dist/ffmpeg.exe")?, &mut dest)?;
    dest.finish()?;
    Ok(())
}
