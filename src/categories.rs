use std::path::{Path, PathBuf};

/// Returns the category subfolder name for a given filename extension.
pub fn category_folder(filename: &str) -> &'static str {
    let ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v" => "Videos",
        "mp3" | "flac" | "wav" | "m4a" | "opus" | "ogg" | "aac" | "wma" => "Music",
        "exe" | "msi" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "apk" => "Programs",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "bz2" | "zst" => "Compressed",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "epub" => "Documents",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" => "Images",
        "iso" | "img" | "vhd" | "vhdx" => "DiskImages",
        _ => "Other",
    }
}

/// Appends the category subfolder to `base_dir` and creates it if needed.
pub fn categorized_dir(base_dir: &Path, filename: &str) -> PathBuf {
    let dir = base_dir.join(category_folder(filename));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_category_folder() {
        assert_eq!(category_folder("movie.mp4"), "Videos");
        assert_eq!(category_folder("track.FLAC"), "Music");
        assert_eq!(category_folder("setup.msi"), "Programs");
        assert_eq!(category_folder("archive.tar.gz"), "Compressed");
        assert_eq!(category_folder("report.pdf"), "Documents");
        assert_eq!(category_folder("photo.png"), "Images");
        assert_eq!(category_folder("ubuntu.iso"), "DiskImages");
        assert_eq!(category_folder("mystery.xyz"), "Other");
    }
}
