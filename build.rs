use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets_dir = manifest_dir.join("assets");
    let _ = fs::create_dir_all(&assets_dir);
    let ico_path = assets_dir.join("icon.ico");

    if !ico_path.exists() {
        write_ico(&ico_path, &[32, 64]).expect("Failed to generate icon.ico");
    }

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();

    // Embed Windows resource icon only when targeting Windows GNU (MinGW)
    if target_os != "windows" || target_env != "gnu" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let res_obj = out_dir.join("app_icon.o");
    let rc_path = assets_dir.join("app.rc");

    // Try finding windres in PATH or WinLibs default location
    let windres_candidates = [
        "windres.exe",
        r"C:\Program Files\WinGet\Packages\BrechtSanders.WinLibs.POSIX.UCRT_Microsoft.Winget.Source_8wekyb3d8bbwe\mingw64\bin\windres.exe",
    ];

    for wr in windres_candidates {
        if let Ok(status) = Command::new(wr)
            .args([
                "-i",
                &rc_path.to_string_lossy(),
                "-o",
                &res_obj.to_string_lossy(),
                "-O",
                "coff",
            ])
            .status()
        {
            if status.success() {
                println!("cargo:rustc-link-arg-bin=rust-idm={}", res_obj.display());
                break;
            }
        }
    }
}

fn write_ico(path: &PathBuf, sizes: &[u32]) -> std::io::Result<()> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for &sz in sizes {
        images.push((sz, make_bmp_dib(sz)));
    }

    let mut f = File::create(path)?;
    // ICONDIR header (6 bytes)
    f.write_all(&0u16.to_le_bytes())?; // reserved
    f.write_all(&1u16.to_le_bytes())?; // type = 1 (ICO)
    f.write_all(&(images.len() as u16).to_le_bytes())?; // count

    let mut offset = 6u32 + (images.len() as u32) * 16;
    for (sz, data) in &images {
        let dim = if *sz >= 256 { 0u8 } else { *sz as u8 };
        f.write_all(&[dim, dim, 0, 0])?; // width, height, colorCount, reserved
        f.write_all(&1u16.to_le_bytes())?; // planes
        f.write_all(&32u16.to_le_bytes())?; // bitCount = 32 RGBA
        f.write_all(&(data.len() as u32).to_le_bytes())?; // bytesInRes
        f.write_all(&offset.to_le_bytes())?; // imageOffset
        offset += data.len() as u32;
    }

    for (_, data) in &images {
        f.write_all(data)?;
    }
    Ok(())
}

fn make_bmp_dib(size: u32) -> Vec<u8> {
    let pixel_bytes = (size * size * 4) as usize;
    let mask_row_bytes = ((size + 31) / 32 * 4) as usize;
    let mask_bytes = mask_row_bytes * size as usize;
    let mut buf = Vec::with_capacity(40 + pixel_bytes + mask_bytes);

    // BITMAPINFOHEADER (40 bytes)
    buf.extend_from_slice(&40u32.to_le_bytes()); // biSize
    buf.extend_from_slice(&(size as i32).to_le_bytes()); // biWidth
    buf.extend_from_slice(&((size * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
    buf.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
    buf.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
    buf.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
    buf.extend_from_slice(&(pixel_bytes as u32).to_le_bytes()); // biSizeImage
    buf.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
    buf.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrUsed
    buf.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant

    // Bottom-up BGRA pixels
    let s = size as f32;
    for y_inv in 0..size {
        let y = size - 1 - y_inv;
        for x in 0..size {
            let px = (x as f32 + 0.5) / s;
            let py = (y as f32 + 0.5) / s;
            let r = 0.22;
            let dx = (px - 0.5).abs() - (0.5 - r);
            let dy = (py - 0.5).abs() - (0.5 - r);
            let dist =
                (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - r;

            if dist > 0.0 {
                buf.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let mut rgba = [18u8, 22, 36, 255];
            if dist > -0.055 {
                rgba = [59, 130, 246, 255];
            }
            if (0.24..=0.76).contains(&px) && (0.73..=0.81).contains(&py) {
                rgba = [16, 185, 129, 255];
            }
            if (px - 0.5).abs() <= 0.055 && (0.19..=0.60).contains(&py) {
                rgba = [34, 211, 238, 255];
            }
            let chevron_y = 0.63 - (px - 0.5).abs();
            if (0.28..=0.72).contains(&px) && (py - chevron_y).abs() <= 0.065 {
                rgba = [59, 130, 246, 255];
            }
            // BGRA order
            buf.extend_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
        }
    }

    // AND mask (all 0s since alpha channel is used)
    buf.resize(buf.len() + mask_bytes, 0);
    buf
}
