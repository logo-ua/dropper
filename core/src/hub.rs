//! What is on its way, in both directions, and who is listening.

use crate::{names, zip};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::{mpsc, watch};

/// A phone that has not asked for news for this long has gone to sleep.
const SILENCE: Duration = Duration::from_secs(4);
/// An upload nobody continues is given up after this long.
const FORGOTTEN: Duration = Duration::from_secs(20 * 60);
/// What a file is called until all of it is here.
const UNFINISHED: &str = ".kraplia";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    /// From the phone to the computer.
    In,
    /// From the computer to the phone.
    Out,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stage {
    Waiting,
    Moving,
    Done,
    Failed,
}

/// How much the phone is sending in one go, this file included.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Batch {
    /// The phone's own number for it; 0 for what the computer sends.
    pub id: u32,
    pub count: u32,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: u64,
    pub way: Way,
    pub name: String,
    pub size: u64,
    pub kind: &'static str,
    pub folder: bool,
    pub stage: Stage,
    pub moved: u64,
    pub error: Option<&'static str>,
    pub batch: Batch,
    #[serde(skip)]
    pub path: PathBuf,
}

/// One file coming in. It may arrive in several requests, so a phone that fell
/// asleep or lost the network carries on where it stopped.
pub struct Upload {
    pub id: u64,
    pub size: u64,
    key: String,
    name: String,
    modified: Option<SystemTime>,
    folder: PathBuf,
    part: PathBuf,
    /// Empty once the file is complete.
    pub file: tokio::sync::Mutex<Option<tokio::fs::File>>,
    /// Counts requests: a newer one takes over from one that hangs.
    pub turn: watch::Sender<u64>,
    touched: Mutex<Instant>,
}

struct Phone {
    name: String,
    seen: Instant,
    asking: u32,
}

/// What the phone has of a file it is taking. Chrome on Android fetches a large
/// one in several pieces at once, and any browser may come back for the rest.
#[derive(Default)]
struct Taken {
    /// Apart from each other and in order.
    parts: Vec<(u64, u64)>,
    /// Requests that are under way.
    hands: u32,
}

impl Taken {
    fn add(&mut self, from: u64, to: u64) {
        let (mut from, mut to) = (from, to);
        self.parts.retain(|&(a, b)| {
            let touches = a <= to && b >= from;
            if touches {
                (from, to) = (from.min(a), to.max(b));
            }
            !touches
        });
        let at = self.parts.partition_point(|p| p.0 < from);
        self.parts.insert(at, (from, to));
    }

    fn bytes(&self) -> u64 {
        self.parts.iter().map(|(a, b)| b - a).sum()
    }
}

#[derive(Default)]
struct State {
    last_id: u64,
    items: Vec<Item>,
    taken: HashMap<u64, Taken>,
    uploads: HashMap<String, Arc<Upload>>,
    /// Called off on either side. A browser may repeat a request by itself, and
    /// that must not bring them back.
    stopped: HashSet<String>,
    phones: HashMap<String, Phone>,
    /// Finished since the host was last told.
    arrived: Vec<PathBuf>,
}

impl State {
    fn item(&mut self, id: u64) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    /// The secret part of the address.
    pub token: String,
    pub folder: PathBuf,
    pub computer: String,
    pub language: String,
    /// "kraplia-7f3a.local"
    pub host: String,
    pub port: u16,
    /// The same server at another port, which a page counts as a foreign site.
    pub aside: u16,
}

pub struct Hub {
    state: Mutex<State>,
    config: Mutex<Config>,
    version: watch::Sender<u64>,
    /// Receives each batch of files once all of it has arrived.
    arrivals: mpsc::UnboundedSender<Vec<PathBuf>>,
}

#[derive(Serialize)]
pub struct Overview {
    pub items: Vec<Item>,
    pub phones: Vec<String>,
}

impl Overview {
    /// Bytes gone and bytes in all for what is moving now. Files of a batch that
    /// are still on the phone count too, or progress would run back and forth.
    pub fn progress(&self) -> Option<(u64, u64)> {
        let mut batches = HashSet::new();
        let (mut moved, mut size) = (0, 0);
        for item in self.items.iter().filter(|i| i.stage == Stage::Moving) {
            if item.batch.id == 0 {
                moved += item.moved;
                size += item.size;
            } else if batches.insert(item.batch.id) {
                let group = || self.items.iter().filter(|i| i.batch.id == item.batch.id);
                moved += group().map(|i| i.moved).sum::<u64>();
                size += group().map(|i| i.batch.size).max().unwrap_or_default();
            }
        }
        (size > 0).then_some((moved.min(size), size))
    }
}

pub fn problem(e: &io::Error) -> &'static str {
    match e.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => "disk_full",
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => "denied",
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => "gone",
        io::ErrorKind::FileTooLarge => "too_large",
        _ => "other",
    }
}

pub fn random_token() -> String {
    const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut raw = [0u8; 26]; // 130 bits
    getrandom::fill(&mut raw).expect("the system has randomness");
    raw.iter().map(|b| ALPHABET[(b & 31) as usize] as char).collect()
}

/// Deletes what was half-received when the program last stopped.
pub fn sweep(folder: &Path) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let ours = entry.file_name().to_string_lossy().ends_with(UNFINISHED);
        if ours && entry.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

impl Hub {
    pub fn new(config: Config) -> (Arc<Self>, mpsc::UnboundedReceiver<Vec<PathBuf>>) {
        let (arrivals, inbox) = mpsc::unbounded_channel();
        let hub = Self {
            state: Mutex::default(),
            config: Mutex::new(config),
            version: watch::Sender::new(1),
            arrivals,
        };
        (Arc::new(hub), inbox)
    }

    pub fn config(&self) -> Config {
        self.config.lock().unwrap().clone()
    }

    pub fn configure(&self, change: impl FnOnce(&mut Config)) {
        change(&mut self.config.lock().unwrap());
        self.touch();
    }

    /// Compares every byte, so the time taken says nothing about the token.
    pub fn is_invited(&self, token: &str) -> bool {
        let config = self.config.lock().unwrap();
        let own = config.token.as_bytes();
        !own.is_empty()
            && own.len() == token.len()
            && own.iter().zip(token.as_bytes()).fold(0, |acc, (a, b)| acc | (a ^ b)) == 0
    }

    pub fn changes(&self) -> watch::Receiver<u64> {
        self.version.subscribe()
    }

    fn touch(&self) {
        self.version.send_modify(|v| *v += 1);
    }

    fn change<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        let out = f(&mut self.state.lock().unwrap());
        self.touch();
        out
    }

    pub fn overview(&self) -> Overview {
        let state = self.state.lock().unwrap();
        Overview {
            items: state.items.clone(),
            phones: state
                .phones
                .values()
                .filter(|p| p.asking > 0 || p.seen.elapsed() < SILENCE)
                .map(|p| p.name.clone())
                .collect(),
        }
    }

    pub fn item(&self, id: u64) -> Option<Item> {
        self.state.lock().unwrap().item(id).cloned()
    }

    pub fn is_moving(&self) -> bool {
        self.state.lock().unwrap().items.iter().any(|i| i.stage == Stage::Moving)
    }

    /// No phone is here, and nothing is under way or waiting to be told about.
    pub fn is_alone(&self) -> bool {
        let state = self.state.lock().unwrap();
        state.phones.is_empty() && state.uploads.is_empty() && state.arrived.is_empty() && !state.items.iter().any(|i| i.stage == Stage::Moving)
    }

    // ---------------------------------------------------------------- phones

    /// The phone listens for news. It counts as present until it stops, and a
    /// little longer in case it only reconnects.
    pub fn listen(self: &Arc<Self>, id: &str, name: &str) -> Listening {
        let name: String = name.chars().filter(|c| !c.is_control()).take(40).collect();
        self.change(|s| {
            let phone = s.phones.entry(id.to_owned()).or_insert_with(|| Phone {
                name: String::new(),
                seen: Instant::now(),
                asking: 0,
            });
            phone.name = name.clone();
            phone.asking += 1;
        });
        Listening { hub: self.clone(), id: id.to_owned(), name }
    }

    /// The page was closed or put aside.
    pub fn leave(&self, id: &str) {
        self.change(|s| s.phones.remove(id));
    }

    // ---------------------------------------------------------------- to the phone

    /// Looks through folders, so it may take a while.
    pub fn offer(&self, paths: impl IntoIterator<Item = PathBuf>) -> usize {
        let mut fresh = Vec::new();
        for path in paths {
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            let Ok(content) = zip::gather(&path, &name, 0) else { continue };
            let folder = content[0].folder;
            let size = content.iter().map(|e| e.size).sum();
            fresh.push(Item {
                id: 0,
                way: Way::Out,
                kind: if folder { "folder" } else { names::kind(&name) },
                name,
                size,
                folder,
                stage: Stage::Waiting,
                moved: 0,
                error: None,
                batch: Batch { id: 0, count: 1, size },
                path,
            });
        }
        let count = fresh.len();
        self.change(|s| {
            for mut item in fresh {
                // the same file dropped twice is sent again, not listed twice
                s.items.retain(|i| i.way == Way::In || i.path != item.path || i.stage == Stage::Moving);
                item.id = s.next_id();
                s.items.insert(0, item);
            }
        });
        count
    }

    /// What the phone can take, latest first.
    pub fn offered(&self) -> Vec<Item> {
        let state = self.state.lock().unwrap();
        state.items.iter().filter(|i| i.way == Way::Out && i.stage != Stage::Failed).cloned().collect()
    }

    /// A request that takes a file from this byte on. The one that comes alone and from the
    /// beginning starts afresh; whoever asks for the rest has what is before it.
    pub fn taking(&self, id: u64, from: u64) {
        let mut state = self.state.lock().unwrap();
        let taken = state.taken.entry(id).or_default();
        if taken.hands == 0 && (from == 0 || taken.parts.is_empty()) {
            taken.parts = if from == 0 { Vec::new() } else { vec![(0, from)] };
        }
        taken.hands += 1;
    }

    /// These bytes of a file are on their way.
    pub fn handed(&self, id: u64, from: u64, to: u64) {
        self.change(|s| {
            let Some(taken) = s.taken.get_mut(&id) else { return };
            taken.add(from, to);
            let moved = taken.bytes();
            if let Some(i) = s.item(id) {
                i.stage = if moved < i.size { Stage::Moving } else { Stage::Done };
                i.moved = moved.min(i.size);
            }
        });
    }

    /// A request for a file has come to its end, whatever it has brought. When it was the last
    /// one and something is missing, the file is on offer again.
    pub fn let_go(&self, id: u64) {
        self.change(|s| {
            let Some(taken) = s.taken.get_mut(&id) else { return };
            taken.hands = taken.hands.saturating_sub(1);
            if taken.hands > 0 {
                return;
            }
            if let Some(i) = s.item(id).filter(|i| i.stage == Stage::Moving) {
                i.stage = Stage::Waiting;
                i.moved = 0;
            }
        });
    }

    /// So much of a file has gone into an archive.
    pub fn sending(&self, id: u64, moved: u64) {
        self.change(|s| {
            if let Some(i) = s.item(id) {
                i.stage = Stage::Moving;
                i.moved = moved.min(i.size);
            }
        });
    }

    pub fn sent(&self, id: u64) {
        self.change(|s| {
            if let Some(i) = s.item(id) {
                i.stage = Stage::Done;
                i.moved = i.size;
            }
        });
    }

    /// The phone stopped half-way: the file stays on offer.
    pub fn interrupted(&self, id: u64) {
        self.change(|s| {
            if let Some(i) = s.item(id).filter(|i| i.stage == Stage::Moving) {
                i.stage = Stage::Waiting;
                i.moved = 0;
            }
        });
    }

    pub fn fail(&self, id: u64, error: &'static str) {
        self.change(|s| {
            if let Some(i) = s.item(id) {
                i.stage = Stage::Failed;
                i.error = Some(error);
            }
        });
    }

    // ---------------------------------------------------------------- from the phone

    pub fn upload(&self, key: &str) -> Option<Arc<Upload>> {
        self.state.lock().unwrap().uploads.get(key).cloned()
    }

    pub fn is_stopped(&self, key: &str) -> bool {
        self.state.lock().unwrap().stopped.contains(key)
    }

    /// The phone names every upload itself, so a repeated request finds it.
    pub async fn open(
        &self,
        key: &str,
        name: &str,
        size: u64,
        modified: Option<SystemTime>,
        batch: Batch,
    ) -> io::Result<Arc<Upload>> {
        if let Some(known) = self.upload(key) {
            return Ok(known);
        }
        let folder = self.config().folder;
        let name = names::clean(name);
        let (file, part) = {
            let (folder, name) = (folder.clone(), format!("{name}{UNFINISHED}"));
            tokio::task::spawn_blocking(move || {
                std::fs::create_dir_all(&folder)?;
                if fs4::available_space(&folder).is_ok_and(|free| free < size) {
                    return Err(io::ErrorKind::StorageFull.into());
                }
                names::claim(&folder, &name)
            })
            .await
            .map_err(io::Error::other)??
        };
        let (upload, spare) = self.change(|s| {
            if s.stopped.contains(key) {
                return (None, Some(part)); // called off a moment ago
            }
            if let Some(known) = s.uploads.get(key) {
                return (Some(known.clone()), Some(part)); // two requests raced
            }
            let upload = Arc::new(Upload {
                id: s.next_id(),
                size,
                key: key.to_owned(),
                name: name.clone(),
                modified,
                folder,
                part: part.clone(),
                file: tokio::sync::Mutex::new(Some(file.into())),
                turn: watch::Sender::new(0),
                touched: Mutex::new(Instant::now()),
            });
            s.uploads.insert(key.to_owned(), upload.clone());
            let item = Item {
                id: upload.id,
                way: Way::In,
                kind: names::kind(&name),
                name,
                size,
                folder: false,
                stage: Stage::Moving,
                moved: 0,
                error: None,
                batch,
                path: part,
            };
            s.items.insert(0, item);
            (Some(upload), None)
        });
        if let Some(spare) = spare {
            let _ = tokio::fs::remove_file(spare).await;
        }
        upload.ok_or_else(|| io::ErrorKind::NotFound.into())
    }

    pub fn received(&self, upload: &Upload) -> u64 {
        // a finished file may already be off the list
        self.item(upload.id).map_or(upload.size, |i| i.moved)
    }

    pub fn advance(&self, upload: &Upload, bytes: u64) {
        *upload.touched.lock().unwrap() = Instant::now();
        self.change(|s| {
            if let Some(i) = s.item(upload.id) {
                i.moved += bytes;
                i.stage = Stage::Moving;
            }
        });
    }

    /// The connection broke; the phone may come back for the rest.
    pub fn pause(&self, upload: &Upload) {
        self.change(|s| {
            if let Some(i) = s.item(upload.id).filter(|i| i.stage == Stage::Moving) {
                i.stage = Stage::Waiting;
            }
        });
    }

    /// Gives the finished file its real name.
    pub async fn finish(&self, upload: &Upload, file: tokio::fs::File) -> io::Result<PathBuf> {
        let file = file.into_std().await;
        let (part, folder, name, modified) =
            (upload.part.clone(), upload.folder.clone(), upload.name.clone(), upload.modified);
        let path = tokio::task::spawn_blocking(move || {
            if let Some(time) = modified {
                let _ = file.set_modified(time);
            }
            drop(file);
            // the empty file that holds the name is replaced by the real one
            let (holder, path) = names::claim(&folder, &name)?;
            drop(holder);
            std::fs::rename(&part, &path).inspect_err(|_| {
                let _ = std::fs::remove_file(&path);
            })?;
            Ok::<_, io::Error>(path)
        })
        .await
        .map_err(io::Error::other)??;

        self.change(|s| {
            s.arrived.push(path.clone());
            if let Some(i) = s.item(upload.id) {
                i.stage = Stage::Done;
                i.moved = i.size;
                i.path = path.clone();
                if let Some(name) = path.file_name() {
                    i.name = name.to_string_lossy().into_owned();
                }
            }
        });
        Ok(path)
    }

    /// Stops an upload and deletes what has arrived of it.
    pub async fn abandon(&self, key: &str, error: Option<&'static str>) {
        let upload = self.change(|s| {
            s.stopped.insert(key.to_owned());
            s.uploads.remove(key)
        });
        let Some(upload) = upload else { return };
        upload.turn.send_modify(|n| *n += 1); // whoever is writing lets go
        let file = upload.file.lock().await.take();
        if self.item(upload.id).is_none_or(|i| i.stage == Stage::Done) {
            return; // finished long ago
        }
        if let Some(file) = file {
            drop(file.into_std().await);
        }
        let _ = tokio::fs::remove_file(&upload.part).await;
        self.change(|s| match error {
            Some(error) => {
                if let Some(i) = s.item(upload.id) {
                    i.stage = Stage::Failed;
                    i.error = Some(error);
                }
            }
            None => s.items.retain(|i| i.id != upload.id),
        });
    }

    // ---------------------------------------------------------------- the list

    /// Takes one line off the list, stopping the transfer if it is under way.
    pub async fn dismiss(&self, id: u64) {
        let key = self.state.lock().unwrap().uploads.values().find(|u| u.id == id).map(|u| u.key.clone());
        if let Some(key) = key {
            self.abandon(&key, None).await;
        }
        self.change(|s| {
            s.items.retain(|i| i.id != id);
            s.taken.remove(&id);
        });
    }

    pub fn clear_finished(&self) {
        self.change(|s| {
            s.items.retain(|i| !matches!(i.stage, Stage::Done | Stage::Failed));
            let State { items, taken, .. } = s;
            taken.retain(|id, _| items.iter().any(|i| i.id == *id));
        });
    }

    /// Runs every second or so: hands a complete batch to the host, notices
    /// phones that left without a word, and gives up on lost uploads.
    pub async fn tend(&self) {
        let (arrived, lost, left) = {
            let mut state = self.state.lock().unwrap();
            let busy = state.items.iter().any(|i| i.way == Way::In && i.stage == Stage::Moving);
            let arrived = if busy { Vec::new() } else { std::mem::take(&mut state.arrived) };
            let lost: Vec<String> = state
                .uploads
                .values()
                .filter(|u| u.touched.lock().unwrap().elapsed() > FORGOTTEN)
                .map(|u| u.key.clone())
                .collect();
            let before = state.phones.len();
            state.phones.retain(|_, p| p.asking > 0 || p.seen.elapsed() < SILENCE);
            (arrived, lost, state.phones.len() != before)
        };
        if left {
            self.touch();
        }
        if !arrived.is_empty() {
            let _ = self.arrivals.send(arrived);
        }
        for key in lost {
            self.abandon(&key, Some("lost")).await;
        }
    }

    /// Leaves no half-received files behind.
    pub async fn close(&self) {
        let keys: Vec<String> = self.state.lock().unwrap().uploads.keys().cloned().collect();
        for key in keys {
            self.abandon(&key, None).await;
        }
    }
}

pub struct Listening {
    hub: Arc<Hub>,
    id: String,
    name: String,
}

impl Listening {
    /// Said goodbye and is still listening: the page came back to life.
    pub fn renew(&self) {
        let mut state = self.hub.state.lock().unwrap();
        if !state.phones.contains_key(&self.id) {
            state.phones.insert(self.id.clone(), Phone { name: self.name.clone(), seen: Instant::now(), asking: 1 });
            drop(state);
            self.hub.touch();
        }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        let mut state = self.hub.state.lock().unwrap();
        if let Some(phone) = state.phones.get_mut(&self.id) {
            phone.asking = phone.asking.saturating_sub(1);
            phone.seen = Instant::now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Taken;

    #[test]
    fn pieces_come_together() {
        let mut t = Taken::default();
        for (from, to) in [(0, 10), (40, 50), (20, 30), (60, 70)] {
            t.add(from, to);
        }
        assert_eq!((t.parts.as_slice(), t.bytes()), ([(0, 10), (20, 30), (40, 50), (60, 70)].as_slice(), 40));
        t.add(10, 20); // closes a gap exactly
        t.add(45, 65); // over the edges
        assert_eq!((t.parts.as_slice(), t.bytes()), ([(0, 30), (40, 70)].as_slice(), 60));
        t.add(5, 6);
        t.add(30, 40);
        assert_eq!(t.parts, [(0, 70)]);
    }
}
