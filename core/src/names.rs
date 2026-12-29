//! File names: what a phone sends has to be safe to write on Windows.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// Room for " (12)" and a temporary suffix inside the 255 the file system allows.
const LONGEST: usize = 200;

/// Windows counts UTF-16 units, everyone else bytes.
fn length(s: &str) -> usize {
    if cfg!(windows) { s.encode_utf16().count() } else { s.len() }
}

/// Keeps the last part of a path and drops whatever Windows refuses in a name.
pub fn clean(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let kept: String = last
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let kept = kept.trim().trim_end_matches(['.', ' ']).trim_start_matches(' ');
    if kept.is_empty() || kept.chars().all(|c| c == '.') {
        return "File".into();
    }
    let (stem, extension) = split(kept);
    // CON, NUL and friends are devices, whatever the extension
    let device = stem.to_ascii_uppercase();
    let numbered = |p: &str| device.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    let reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT");
    let mut stem = if reserved { format!("_{stem}") } else { stem.to_owned() };
    let extension = if extension.len() > 24 { String::new() } else { extension.to_owned() };
    while length(&stem) + length(&extension) > LONGEST {
        stem.pop();
    }
    format!("{}{extension}", stem.trim_end())
}

/// "photo.tar.gz" -> ("photo.tar", ".gz")
fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    }
}

/// "a.jpg", "a (2).jpg", "a (3).jpg"…
pub fn numbered(name: &str) -> impl Iterator<Item = String> + '_ {
    let (stem, extension) = split(name);
    std::iter::once(name.to_owned()).chain((2..).map(move |n| format!("{stem} ({n}){extension}")))
}

/// Creates the file under the first name nobody has taken. Whoever creates it
/// owns the name, so two files arriving at once never end up in one place.
pub fn claim(folder: &Path, name: &str) -> io::Result<(File, PathBuf)> {
    for candidate in numbered(name) {
        let path = folder.join(candidate);
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((file, path)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            // Windows says "denied" when a folder has the name
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && path.is_dir() => {}
            Err(e) => return Err(e),
        }
    }
    unreachable!("numbers do not run out")
}

fn extension(name: &str) -> String {
    split(name).1.trim_start_matches('.').to_ascii_lowercase()
}

/// Decides the glyph, and whether the phone can show a preview.
pub fn kind(name: &str) -> &'static str {
    match extension(name).as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "avif" | "tif" | "tiff" | "bmp" | "svg" | "dng" => "image",
        "mp4" | "mov" | "m4v" | "mkv" | "avi" | "webm" | "wmv" | "3gp" | "hevc" | "mpg" | "mpeg" | "ts" => "video",
        "mp3" | "m4a" | "wav" | "flac" | "aac" | "ogg" | "opus" | "aiff" | "caf" | "amr" | "m4b" => "audio",
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" => "archive",
        "iso" | "img" | "dmg" | "vhd" | "vhdx" => "disk",
        "exe" | "msi" | "msix" | "apk" | "ipa" | "bat" | "cmd" | "ps1" => "app",
        "pdf" | "epub" | "fb2" | "djvu" | "txt" | "rtf" | "doc" | "docx" | "odt" | "xls" | "xlsx" | "csv" | "ppt"
        | "pptx" | "pages" | "numbers" | "key" | "md" => "book",
        _ => "other",
    }
}

pub fn runs_code(name: &str) -> bool {
    const KINDS: [&str; 17] = [
        "exe", "msi", "msix", "appx", "bat", "cmd", "com", "scr", "pif", "ps1", "vbs", "js", "jse", "wsf", "hta",
        "lnk", "reg",
    ];
    KINDS.contains(&extension(name).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_a_phone_are_made_safe() {
        assert_eq!(clean("IMG_0412.HEIC"), "IMG_0412.HEIC");
        assert_eq!(clean("Їжак і ґава.pdf"), "Їжак і ґава.pdf");
        assert_eq!(clean("../../Windows/System32/evil.dll"), "evil.dll");
        assert_eq!(clean(r"C:\Users\me\a.txt"), "a.txt");
        assert_eq!(clean("Рахунок: №5?.docx"), "Рахунок  №5.docx");
        assert_eq!(clean("name. . ."), "name");
        assert_eq!(clean("nul"), "_nul");
        assert_eq!(clean("COM1.txt"), "_COM1.txt");
        assert_eq!(clean("COMPANY.txt"), "COMPANY.txt");
        assert_eq!(clean(".."), "File");
        assert_eq!(clean(""), "File");
        assert_eq!(clean("a\u{0}b\n.txt"), "a b.txt");
        assert_eq!(clean(".gitignore"), ".gitignore");
    }

    #[test]
    fn long_names_keep_their_extension() {
        let long = clean(&format!("{}.jpeg", "ї".repeat(400)));
        assert!(length(&long) <= LONGEST && length(&long) > LONGEST - 4 && long.ends_with(".jpeg"), "{long}");
    }

    #[test]
    fn taken_names_get_a_number() {
        let dir = tempfile::tempdir().unwrap();
        for expected in ["Фото.jpg", "Фото (2).jpg", "Фото (3).jpg"] {
            let (_, path) = claim(dir.path(), "Фото.jpg").unwrap();
            assert_eq!(path.file_name().unwrap(), expected);
        }
    }
}
