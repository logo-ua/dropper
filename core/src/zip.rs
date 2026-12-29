//! Folders travel as a ZIP that is put together on the way out. Nothing is
//! compressed, so the size is known in advance and the phone can show progress.

use crate::names;
use bytes::{Bytes, BytesMut};
use futures_util::Stream;
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::AsyncReadExt;

const LIMIT: u64 = u32::MAX as u64;
const STAMP: usize = 9; // the extra field with the exact time
const PIECE: usize = 256 * 1024;

#[derive(Debug, Clone)]
pub struct Entry {
    /// Which of the packed things it belongs to.
    pub owner: u64,
    /// "Folder/sub/file.txt"; folders end with a slash.
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub modified: u32,
    pub folder: bool,
}

fn seconds(time: io::Result<SystemTime>) -> u32 {
    time.ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs().min(LIMIT) as u32)
}

/// Everything under a path, links not followed.
pub fn gather(root: &Path, name: &str, owner: u64) -> io::Result<Vec<Entry>> {
    let meta = std::fs::metadata(root)?;
    let first = Entry {
        owner,
        name: if meta.is_dir() { format!("{name}/") } else { name.into() },
        path: root.into(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        modified: seconds(meta.modified()),
        folder: meta.is_dir(),
    };
    let mut found = vec![first];
    let mut at = 0;
    while at < found.len() {
        if found[at].folder {
            let (path, prefix) = (found[at].path.clone(), found[at].name.clone());
            let mut inside: Vec<_> = std::fs::read_dir(path)?.flatten().collect();
            inside.sort_by_key(|e| e.file_name());
            for entry in inside {
                let Ok(meta) = entry.metadata() else { continue };
                if !meta.is_dir() && !meta.is_file() {
                    continue;
                }
                let own = entry.file_name().to_string_lossy().into_owned();
                found.push(Entry {
                    owner,
                    name: format!("{prefix}{own}{}", if meta.is_dir() { "/" } else { "" }),
                    path: entry.path(),
                    size: if meta.is_dir() { 0 } else { meta.len() },
                    modified: seconds(meta.modified()),
                    folder: meta.is_dir(),
                });
            }
        }
        at += 1;
    }
    Ok(found)
}

/// Several things side by side; equal names get a number.
pub fn gather_all(roots: &[(u64, PathBuf, String)]) -> io::Result<Vec<Entry>> {
    let mut taken = HashSet::new();
    let mut all = Vec::new();
    for (owner, path, name) in roots {
        let free = names::numbered(name).find(|n| !taken.contains(&n.to_lowercase())).unwrap_or_default();
        taken.insert(free.to_lowercase());
        all.extend(gather(path, &free, *owner)?);
    }
    Ok(all)
}

/// ZIP keeps years since 1980 and even seconds; the exact time goes next to it.
fn dos_time(seconds: u32) -> (u16, u16) {
    let days = (seconds / 86_400) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    if year < 1980 {
        return (0, 0x21);
    }
    let rest = seconds % 86_400;
    let time = (rest / 3600) << 11 | (rest / 60 % 60) << 5 | (rest % 60) / 2;
    (time as u16, ((year - 1980) << 9 | month << 5 | day) as u16)
}

struct Writer(Vec<u8>);

impl Writer {
    fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn small(&mut self, v: u64) -> &mut Self {
        self.u32(v.min(LIMIT) as u32)
    }
    fn stamp(&mut self, modified: u32) -> &mut Self {
        self.u16(0x5455).u16(5);
        self.0.push(1);
        self.u32(modified)
    }
    fn done(&mut self) -> Bytes {
        std::mem::take(&mut self.0).into()
    }
}

fn is_large(e: &Entry) -> bool {
    e.size >= LIMIT
}

/// Folders have nothing to announce later; files get their checksum after the data.
fn flags(e: &Entry) -> u16 {
    if e.folder { 0x0800 } else { 0x0808 }
}

fn version(large: bool) -> u16 {
    if large { 45 } else { 20 }
}

fn head(e: &Entry) -> Bytes {
    let (time, date) = dos_time(e.modified);
    let large = is_large(e);
    let mut w = Writer(Vec::with_capacity(64 + e.name.len()));
    w.u32(0x0403_4b50).u16(version(large)).u16(flags(e)).u16(0).u16(time).u16(date).u32(0);
    let unknown = if large { u32::MAX } else { 0 };
    w.u32(unknown).u32(unknown);
    w.u16(e.name.len() as u16).u16((STAMP + if large { 20 } else { 0 }) as u16);
    w.0.extend(e.name.as_bytes());
    if large {
        w.u16(1).u16(16).u64(0).u64(0);
    }
    w.stamp(e.modified).done()
}

fn tail(e: &Entry, crc: u32) -> Bytes {
    let mut w = Writer(Vec::with_capacity(24));
    w.u32(0x0807_4b50).u32(crc);
    if is_large(e) {
        w.u64(e.size).u64(e.size).done()
    } else {
        w.u32(e.size as u32).u32(e.size as u32).done()
    }
}

fn listing(e: &Entry, crc: u32, offset: u64) -> Bytes {
    let (time, date) = dos_time(e.modified);
    let mut wide = Vec::new();
    if is_large(e) {
        wide.extend([e.size, e.size]);
    }
    if offset >= LIMIT {
        wide.push(offset);
    }
    let extra = STAMP + if wide.is_empty() { 0 } else { 4 + 8 * wide.len() };
    let mut w = Writer(Vec::with_capacity(46 + e.name.len() + extra));
    let needed = version(!wide.is_empty());
    w.u32(0x0201_4b50).u16(3 << 8 | needed).u16(needed).u16(flags(e)).u16(0).u16(time).u16(date).u32(crc);
    w.small(e.size).small(e.size).u16(e.name.len() as u16).u16(extra as u16).u16(0).u16(0).u16(0);
    w.u32(if e.folder { 0o40755 << 16 | 0x10 } else { 0o100644 << 16 }).small(offset);
    w.0.extend(e.name.as_bytes());
    if !wide.is_empty() {
        w.u16(1).u16(8 * wide.len() as u16);
        for v in wide {
            w.u64(v);
        }
    }
    w.stamp(e.modified).done()
}

fn ending(count: u64, offset: u64, size: u64) -> Bytes {
    let mut w = Writer(Vec::with_capacity(98));
    if count >= 0xffff || offset >= LIMIT || size >= LIMIT {
        w.u32(0x0606_4b50).u64(44).u16(3 << 8 | 45).u16(45).u32(0).u32(0).u64(count).u64(count).u64(size).u64(offset);
        w.u32(0x0706_4b50).u32(0).u64(offset + size).u32(1);
    }
    let few = count.min(0xffff) as u16;
    w.u32(0x0605_4b50).u16(0).u16(0).u16(few).u16(few).small(size).small(offset).u16(0).done()
}

/// The exact size of the archive, before a byte of it exists.
pub fn length(entries: &[Entry]) -> u64 {
    let (mut offset, mut directory) = (0, 0);
    for e in entries {
        directory += listing(e, 0, offset).len() as u64;
        offset += head(e).len() as u64;
        if !e.folder {
            offset += e.size + tail(e, 0).len() as u64;
        }
    }
    offset + directory + ending(entries.len() as u64, offset, directory).len() as u64
}

/// What leaves: a piece of the archive, and how much of whose file is in it.
pub struct Piece {
    pub bytes: Bytes,
    pub owner: Option<(u64, u64)>,
}

pub fn stream(entries: Vec<Entry>) -> impl Stream<Item = io::Result<Piece>> {
    let plain = |bytes| Piece { bytes, owner: None };
    async_stream::try_stream! {
        let mut offset = 0u64;
        let mut directory = BytesMut::new();
        for e in &entries {
            let start = offset;
            let front = head(e);
            offset += front.len() as u64;
            yield plain(front);
            let mut crc = crc32fast::Hasher::new();
            if !e.folder {
                let mut file = tokio::fs::File::open(&e.path).await?.take(e.size);
                let mut left = e.size;
                let mut buffer = BytesMut::new();
                while left > 0 {
                    buffer.reserve(PIECE.min(left as usize));
                    let n = file.read_buf(&mut buffer).await?;
                    if n == 0 {
                        Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the file has become shorter"))?;
                    }
                    let bytes = buffer.split().freeze();
                    crc.update(&bytes);
                    left -= n as u64;
                    yield Piece { bytes, owner: Some((e.owner, n as u64)) };
                }
                offset += e.size;
            }
            let crc = crc.finalize();
            if !e.folder {
                let back = tail(e, crc);
                offset += back.len() as u64;
                yield plain(back);
            }
            directory.extend_from_slice(&listing(e, crc, start));
        }
        let size = directory.len() as u64;
        yield plain(directory.freeze());
        yield plain(ending(entries.len() as u64, offset, size));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::StreamExt;
    use std::io::Write;

    async fn pack(entries: Vec<Entry>, to: &Path) -> u64 {
        let mut out = io::BufWriter::new(std::fs::File::create(to).unwrap());
        let mut written = 0;
        let mut pieces = std::pin::pin!(stream(entries));
        while let Some(piece) = pieces.next().await {
            let piece = piece.unwrap();
            written += piece.bytes.len() as u64;
            out.write_all(&piece.bytes).unwrap();
        }
        out.flush().unwrap();
        written
    }

    fn python(script: &str, zip: &Path) -> String {
        let out = std::process::Command::new("python3").args(["-c", script]).arg(zip).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap().trim().into()
    }

    #[test]
    fn dates_are_right() {
        // 2026-12-26 13:45:58 UTC
        let (time, date) = dos_time(1_798_292_758);
        assert_eq!((date >> 9, date >> 5 & 15, date & 31), (46, 12, 26));
        assert_eq!((time >> 11, time >> 5 & 63, (time & 31) * 2), (13, 45, 58));
        assert_eq!(dos_time(0), (0, 0x21));
        // a leap day
        let (_, date) = dos_time(1_709_164_800);
        assert_eq!((date >> 9, date >> 5 & 15, date & 31), (44, 2, 29));
    }

    #[tokio::test]
    async fn other_programs_can_open_it() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().join("Відпустка");
        std::fs::create_dir_all(top.join("Порожня")).unwrap();
        std::fs::create_dir_all(top.join("Море")).unwrap();
        std::fs::write(top.join("Море/хвиля.txt"), "хвиля".repeat(100_000)).unwrap();
        std::fs::write(top.join("empty.txt"), "").unwrap();
        std::fs::write(dir.path().join("Відпустка.jpg"), [7u8; 5000]).unwrap();
        let roots = [
            (1, top.clone(), "Відпустка".to_owned()),
            (2, dir.path().join("Відпустка.jpg"), "Відпустка.jpg".into()),
            (3, dir.path().join("Відпустка.jpg"), "відпустка.JPG".into()),
        ];
        let entries = gather_all(&roots).unwrap();
        let zip = dir.path().join("a.zip");
        let expected = length(&entries);
        assert_eq!(pack(entries, &zip).await, expected);
        assert_eq!(std::fs::metadata(&zip).unwrap().len(), expected);

        let names = python("import sys,zipfile as z; f=z.ZipFile(sys.argv[1]); assert f.testzip() is None; print('|'.join(f.namelist()))", &zip);
        assert_eq!(
            names,
            "Відпустка/|Відпустка/empty.txt|Відпустка/Море/|Відпустка/Порожня/|Відпустка/Море/хвиля.txt|Відпустка.jpg|відпустка (2).JPG"
        );
        let test = std::process::Command::new("unzip").args(["-tq"]).arg(&zip).output().unwrap();
        assert!(test.status.success(), "{}", String::from_utf8_lossy(&test.stdout));
    }

    /// Files and offsets past 4 GB take the wide form of every field.
    #[tokio::test]
    async fn large_files_fit() {
        let dir = tempfile::tempdir().unwrap();
        let big = dir.path().join("big.bin");
        std::fs::File::create(&big).unwrap().set_len(LIMIT + 10).unwrap();
        std::fs::write(dir.path().join("after.txt"), "після").unwrap();
        let entries = gather_all(&[
            (1, big, "big.bin".into()),
            (2, dir.path().join("after.txt"), "after.txt".into()),
        ])
        .unwrap();
        let zip = dir.path().join("b.zip");
        let expected = length(&entries);
        assert_eq!(pack(entries, &zip).await, expected);
        let out = python(
            "import sys,zipfile as z; f=z.ZipFile(sys.argv[1]); print([i.file_size for i in f.infolist()], f.read('after.txt').decode(), f.testzip())",
            &zip,
        );
        assert_eq!(out, "[4294967305, 10] після None");
    }
}
