//! Plays the phone against the real server.

use kraplia_core::{hub, server, Config, Hub, Stage, Way};
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::UnboundedReceiver;

struct Scene {
    runtime: Runtime,
    hub: Arc<Hub>,
    arrivals: UnboundedReceiver<Vec<PathBuf>>,
    dir: tempfile::TempDir,
    port: u16,
    token: String,
    agent: ureq::Agent,
}

fn scene() -> Scene {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("in")).unwrap();
    let token = hub::random_token();
    let (hub, arrivals) = Hub::new(Config {
        token: token.clone(),
        folder: dir.path().join("in"),
        computer: "Ноутбук </script>".into(),
        language: "uk".into(),
        ..Default::default()
    });
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    let listener = runtime.block_on(server::bind(0)).unwrap();
    let port = listener.local_addr().unwrap().port();
    runtime.spawn(server::serve(hub.clone(), listener));
    let agent = ureq::Agent::config_builder().http_status_as_error(false).build().into();
    Scene { runtime, hub, arrivals, dir, port, token, agent }
}

fn noise(length: usize) -> Vec<u8> {
    let mut x = 0x2545_f491_4f6c_dd1d_u64;
    (0..length)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x as u8
        })
        .collect()
}

impl Scene {
    fn url(&self, rest: &str) -> String {
        format!("http://127.0.0.1:{}/d/{}/{rest}", self.port, self.token)
    }

    fn get(&self, rest: &str) -> (u16, Vec<u8>) {
        let mut r = self.agent.get(self.url(rest)).call().unwrap();
        (r.status().as_u16(), r.body_mut().with_config().limit(u64::MAX).read_to_vec().unwrap())
    }

    fn put(&self, key: &str, query: &str, body: &[u8]) -> (u16, Value) {
        let mut r = self.agent.put(self.url(&format!("in/{key}?{query}"))).send(body).unwrap();
        let text = r.body_mut().read_to_string().unwrap();
        (r.status().as_u16(), serde_json::from_str(&text).unwrap_or_default())
    }

    /// Starts an upload by hand, so it can be broken off anywhere.
    fn start_put(&self, key: &str, query: &str, announced: usize, body: &[u8]) -> TcpStream {
        let mut tcp = TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        let head = format!(
            "PUT /d/{}/in/{key}?{query} HTTP/1.1\r\nHost: x\r\nContent-Length: {announced}\r\n\r\n",
            self.token
        );
        tcp.write_all(head.as_bytes()).unwrap();
        tcp.write_all(body).unwrap();
        tcp.flush().unwrap();
        tcp
    }

    fn wait(&self, what: &str, ready: impl Fn(&Hub) -> bool) {
        let start = Instant::now();
        while !ready(&self.hub) {
            assert!(start.elapsed() < Duration::from_secs(10), "waited in vain: {what}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn inbox(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(self.dir.path().join("in"))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    fn arrived(&self, name: &str) -> Vec<u8> {
        std::fs::read(self.dir.path().join("in").join(name)).unwrap()
    }
}

const KEY: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn only_the_invited_get_in() {
    let s = scene();
    let fetch = |path: &str| s.agent.get(format!("http://127.0.0.1:{}{path}", s.port)).call().unwrap().status().as_u16();
    assert_eq!(fetch("/"), 403);
    assert_eq!(fetch("/d/wrong/"), 403);
    assert_eq!(fetch("/d/wrong/news?phone=1"), 403);
    assert_eq!(fetch(&format!("/d/{}x/", s.token)), 403);
    assert_eq!(fetch("/favicon.ico"), 404);
    assert_eq!(fetch(&format!("/d/{}", s.token)), 200); // redirected to the page

    let (status, page) = s.get("");
    let page = String::from_utf8(page).unwrap();
    assert_eq!(status, 200);
    assert!(page.contains("id=\"state\"") && page.contains("Ноутбук \\u003c/script>"), "{page}");
    assert_eq!(s.get("phone.html").0, 404);
    assert_eq!(s.get("../../etc/passwd").0, 404);
}

#[test]
fn a_file_arrives_whole() {
    let mut s = scene();
    let data = noise(3_000_000);
    let taken_on = 1_700_000_000_123_u64;
    let (status, reply) = s.put(KEY, &format!("name=%D0%A4%D0%BE%D1%82%D0%BE.jpeg&size={}&modified={taken_on}", data.len()), &data);
    assert_eq!((status, &reply["done"], &reply["received"]), (200, &true.into(), &data.len().into()));
    assert_eq!(s.inbox(), ["Фото.jpeg"]);
    assert_eq!(s.arrived("Фото.jpeg"), data);
    let modified = std::fs::metadata(s.dir.path().join("in/Фото.jpeg")).unwrap().modified().unwrap();
    assert_eq!(modified.duration_since(SystemTime::UNIX_EPOCH).unwrap().as_millis() as u64, taken_on);

    let item = &s.hub.overview().items[0];
    assert_eq!((item.way, item.stage, item.kind, item.moved), (Way::In, Stage::Done, "image", item.size));

    // the answer may have been lost, so asking again must not create a second file
    assert_eq!(s.put(KEY, &format!("name=x&size={}", data.len()), &data).1["done"], true);
    let (_, again) = s.get(&format!("in/{KEY}"));
    assert_eq!(serde_json::from_slice::<Value>(&again).unwrap()["done"], true);
    assert_eq!(s.inbox().len(), 1);

    s.runtime.block_on(s.hub.tend());
    assert_eq!(s.arrivals.try_recv().unwrap(), [s.dir.path().join("in/Фото.jpeg")]);
    s.runtime.block_on(s.hub.tend());
    assert!(s.arrivals.try_recv().is_err());
}

#[test]
fn pieces_and_empty_files() {
    let s = scene();
    let data = noise(1_000_000);
    let q = |at: usize| format!("name=a.bin&size={}&at={at}", data.len());
    assert_eq!(s.put(KEY, &q(500), &data[500..]).0, 404); // nothing to continue
    let (status, reply) = s.put(KEY, &q(0), &data[..300_000]);
    assert_eq!((status, &reply["received"], &reply["done"]), (200, &300_000.into(), &false.into()));
    assert_eq!(s.inbox(), ["a.bin.kraplia"]);
    let (status, reply) = s.put(KEY, &q(200_000), &data[200_000..]);
    assert_eq!((status, &reply["received"]), (409, &300_000.into()));
    assert_eq!(s.put(KEY, &q(300_000), &data[300_000..]).1["done"], true);
    assert_eq!(s.arrived("a.bin"), data);

    assert_eq!(s.put("ffffffffffffffffffff", "name=empty.txt&size=0", b"").1["done"], true);
    assert_eq!(s.arrived("empty.txt"), b"");
}

#[test]
fn a_broken_connection_is_picked_up() {
    let s = scene();
    let data = noise(4_000_000);
    let q = |at: u64| format!("name=v.mov&size={}&at={at}", data.len());
    drop(s.start_put(KEY, &q(0), data.len(), &data[..1_500_000]));
    s.wait("the pause", |h| h.overview().items.first().is_some_and(|i| i.stage == Stage::Waiting));
    let (_, now) = s.get(&format!("in/{KEY}"));
    let received = serde_json::from_slice::<Value>(&now).unwrap()["received"].as_u64().unwrap();
    assert!(received > 0 && received <= 1_500_000, "{received}");
    assert_eq!(s.put(KEY, &q(received), &data[received as usize..]).1["done"], true);
    assert_eq!(s.arrived("v.mov"), data);
}

/// The phone went to sleep without closing the connection and is back on a new one.
#[test]
fn a_hanging_connection_makes_way() {
    let s = scene();
    let data = noise(2_000_000);
    let q = |at: u64| format!("name=v.mov&size={}&at={at}", data.len());
    let hanging = s.start_put(KEY, &q(0), data.len(), &data[..700_000]);
    s.wait("the first bytes", |h| h.overview().items.first().is_some_and(|i| i.moved == 700_000));
    let asked = Instant::now();
    let (_, now) = s.get(&format!("in/{KEY}"));
    let received = serde_json::from_slice::<Value>(&now).unwrap()["received"].as_u64().unwrap();
    assert_eq!(received, 700_000);
    assert!(asked.elapsed() < Duration::from_secs(2));
    assert_eq!(s.put(KEY, &q(received), &data[received as usize..]).1["done"], true);
    assert_eq!(s.arrived("v.mov"), data);
    drop(hanging);
}

/// iPhones call every camera shot "image.jpg".
#[test]
fn equal_names_do_not_collide() {
    let s = scene();
    std::thread::scope(|scope| {
        for n in 0..12u8 {
            let s = &s;
            scope.spawn(move || {
                let data = vec![n; 40_000 + n as usize];
                let key = format!("key-number-{n:010}");
                assert_eq!(s.put(&key, &format!("name=image.jpg&size={}", data.len()), &data).1["done"], true);
            });
        }
    });
    let names = s.inbox();
    assert_eq!(names.len(), 12, "{names:?}");
    let mut seen: Vec<u8> = names.iter().map(|n| s.arrived(n)[0]).collect();
    seen.sort();
    assert_eq!(seen, (0..12).collect::<Vec<u8>>());
}

#[test]
fn bad_uploads_leave_nothing_behind() {
    let s = scene();
    // more than was announced
    assert_eq!(s.put(KEY, "name=a.bin&size=10", &[1; 500]).0, 507);
    assert_eq!(s.inbox().len(), 0);
    // out of the folder
    s.put("aaaaaaaaaaaaaaaaaaaaaaaa", "name=..%2F..%2Fevil.txt&size=2", b"hi");
    s.put("bbbbbbbbbbbbbbbbbbbbbbbb", "name=..%5C..%5Cevil.txt&size=2", b"hi");
    assert_eq!(s.inbox(), ["evil (2).txt", "evil.txt"]);
    // more than the disk can take
    let (status, reply) = s.put("cccccccccccccccccccccccc", "name=huge.bin&size=9000000000000000", b"x");
    assert_eq!((status, &reply["error"]), (507, &"disk_full".into()));
    // cancelled half-way, from the phone and from the computer
    for by_phone in [true, false] {
        s.hub.clear_finished();
        let key = format!("dddddddddddddddddddddd{by_phone}");
        s.put(&key, "name=half.bin&size=100", &[1; 50]);
        assert!(s.inbox().contains(&"half.bin.kraplia".to_owned()));
        if by_phone {
            s.agent.delete(s.url(&format!("in/{key}"))).call().unwrap();
        } else {
            let id = s.hub.overview().items[0].id;
            s.runtime.block_on(s.hub.dismiss(id));
        }
        assert!(!s.inbox().iter().any(|n| n.starts_with("half")), "{:?}", s.inbox());
        assert_eq!(s.hub.overview().items.len(), 0);
        // a request the browser repeats by itself comes too late
        let (status, reply) = s.put(&key, "name=half.bin&size=100", &[1; 50]);
        assert_eq!((status, &reply["error"]), (410, &"stopped".into()));
        assert_eq!(s.get(&format!("in/{key}")).0, 410);
        assert_eq!(s.hub.overview().items.len(), 0);
    }
    // the program quits in the middle, or did not get to clean up
    s.put("eeeeeeeeeeeeeeeeeeeeeeee", "name=half.bin&size=100", &[1; 50]);
    s.runtime.block_on(s.hub.close());
    std::fs::write(s.dir.path().join("in/old.mov.kraplia"), "x").unwrap();
    hub::sweep(&s.dir.path().join("in"));
    assert_eq!(s.inbox(), ["evil (2).txt", "evil.txt"]);
}

/// "Cancel" while the bytes are still coming in.
#[test]
fn cancelling_stops_a_running_upload() {
    let s = scene();
    for sent in [0, 40_000] {
        let key = format!("{KEY}{sent}");
        let running = s.start_put(&key, "name=v.mov&size=900000", 900_000, &vec![3; sent]);
        s.wait("the start", |h| h.overview().items.first().is_some_and(|i| i.moved == sent as u64));
        let status = s.agent.delete(s.url(&format!("in/{key}"))).call().unwrap().status().as_u16();
        assert_eq!((status, s.inbox(), s.hub.overview().items.len()), (204, vec![], 0), "after {sent}");
        drop(running);
    }
}

#[test]
fn files_leave_whole_or_in_parts() {
    let s = scene();
    let data = noise(2_500_000);
    let file = s.dir.path().join("Кошторис 2026.pdf");
    std::fs::write(&file, &data).unwrap();
    assert_eq!(s.hub.offer([file.clone(), s.dir.path().join("missing")]), 1);
    let id = s.hub.offered()[0].id;

    // a look changes nothing, saving does
    let (status, whole) = s.get(&format!("out/{id}/x.pdf"));
    assert_eq!((status, whole == data), (200, true));
    assert_eq!(s.hub.item(id).unwrap().stage, Stage::Waiting);
    s.agent.post(s.url(&format!("out/{id}"))).send_empty().unwrap();
    assert_eq!(s.hub.item(id).unwrap().stage, Stage::Done);
    s.hub.interrupted(id); // only what is moving can be interrupted
    assert_eq!(s.hub.item(id).unwrap().stage, Stage::Done);
    let r = s.agent.get(s.url(&format!("out/{id}/x.pdf?save"))).call().unwrap();
    let headers = r.headers().clone();
    assert_eq!(headers["content-type"], "application/pdf");
    assert_eq!(headers["content-length"], "2500000");
    let plain = "_".repeat("Кошторис".chars().count());
    let expected = format!("attachment; filename=\"{plain} 2026.pdf\"; filename*=UTF-8''%D0%9A");
    assert!(headers["content-disposition"].to_str().unwrap().starts_with(&expected));
    assert!(r.into_body().into_with_config().limit(u64::MAX).read_to_vec().unwrap() == data);
    s.wait("the end", |h| h.item(id).unwrap().stage == Stage::Done);

    let part = |range: &str| {
        let mut r = s.agent.get(s.url(&format!("out/{id}/x.pdf"))).header("Range", range).call().unwrap();
        let shown = r.headers().get("content-range").map(|v| v.to_str().unwrap().to_owned());
        (r.status().as_u16(), shown, r.body_mut().read_to_vec().unwrap())
    };
    assert_eq!(part("bytes=0-1"), (206, Some("bytes 0-1/2500000".into()), data[..2].to_vec()));
    assert_eq!(part("bytes=2499990-"), (206, Some("bytes 2499990-2499999/2500000".into()), data[2_499_990..].to_vec()));
    assert_eq!(part("bytes=2500000-").0, 416);

    // gone in the meantime: the phone's page stays where it is
    std::fs::remove_file(&file).unwrap();
    assert_eq!(s.get(&format!("out/{id}/x.pdf?save")).0, 204);
    assert_eq!((s.hub.item(id).unwrap().stage, s.hub.item(id).unwrap().error), (Stage::Failed, Some("gone")));
    assert_eq!(s.get("out/999/x?save").0, 204);
}

/// Chrome on Android takes a large file in several pieces at once and closes each connection where the next piece begins.
#[test]
fn a_file_may_be_taken_in_pieces_at_once() {
    use std::io::Read;
    let s = scene();
    let size = 300_000_000u64; // more than fits into the buffers on the way
    let file = s.dir.path().join("film.mp4");
    std::fs::File::create(&file).unwrap().set_len(size).unwrap();
    s.hub.offer([file]);
    let id = s.hub.offered()[0].id;
    let begin = |range: Option<u64>| {
        let mut tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        let range = range.map(|from| format!("Range: bytes={from}-\r\n")).unwrap_or_default();
        write!(tcp, "GET /d/{}/out/{id}/film.mp4?save HTTP/1.1\r\nHost: x\r\nConnection: close\r\n{range}\r\n", s.token).unwrap();
        tcp
    };
    // reads so much and hangs up; the head of the answer is in it, so it is always a little less than asked
    let take = |mut tcp: TcpStream, bytes: u64| {
        let mut left = bytes;
        let mut piece = vec![0; 1 << 16];
        while left > 0 {
            let most = piece.len().min(left as usize);
            match tcp.read(&mut piece[..most]).unwrap() {
                0 => break,
                n => left -= n as u64,
            }
        }
    };
    let first = begin(None);
    s.wait("the first", |h| h.item(id).unwrap().stage == Stage::Moving); // only then does the browser know that there may be more
    let (second, third) = (begin(Some(size / 3)), begin(Some(size / 3 * 2)));
    // the last piece is the first to arrive: that is not the whole file yet
    take(third, u64::MAX);
    s.wait("the last third", |h| h.item(id).unwrap().moved >= size / 3);
    assert_eq!(s.hub.item(id).unwrap().stage, Stage::Moving);
    std::thread::scope(|scope| {
        scope.spawn(|| take(first, size / 3 + 9000));
        scope.spawn(|| take(second, size / 3 + 9000));
    });
    s.wait("the end", |h| h.item(id).unwrap().stage == Stage::Done);
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!((s.hub.item(id).unwrap().stage, s.hub.item(id).unwrap().moved), (Stage::Done, size)); // and it stays so

    // taken once more, but broken off; the browser comes back for the rest
    take(begin(None), 90_000_000);
    s.wait("the break", |h| h.item(id).unwrap().stage == Stage::Waiting);
    let rest = begin(Some(80_000_000));
    s.wait("the rest", |h| h.item(id).unwrap().stage == Stage::Moving);
    assert!(s.hub.item(id).unwrap().moved >= 80_000_000);
    take(rest, u64::MAX);
    s.wait("the end again", |h| h.item(id).unwrap().stage == Stage::Done);
}

#[test]
fn an_empty_file_gets_there_too() {
    let s = scene();
    let file = s.dir.path().join("empty.txt");
    std::fs::File::create(&file).unwrap();
    s.hub.offer([file]);
    let id = s.hub.offered()[0].id;
    assert_eq!(s.get(&format!("out/{id}/empty.txt?save")), (200, vec![]));
    s.wait("the end", |h| h.item(id).unwrap().stage == Stage::Done);
}

#[test]
fn a_download_broken_off_stays_on_offer() {
    let s = scene();
    let file = s.dir.path().join("film.mkv");
    std::fs::File::create(&file).unwrap().set_len(80_000_000).unwrap();
    s.hub.offer([file]);
    let id = s.hub.offered()[0].id;
    let mut tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    write!(tcp, "GET /d/{}/out/{id}/film.mkv?save HTTP/1.1\r\nHost: x\r\n\r\n", s.token).unwrap();
    tcp.read_exact(&mut vec![0; 3_000_000]).unwrap();
    let now = s.hub.item(id).unwrap();
    assert!(now.stage == Stage::Moving && now.moved >= 2_900_000, "{now:?}");
    drop(tcp);
    s.wait("the way back", |h| h.item(id).unwrap().stage == Stage::Waiting);
}

#[test]
fn folders_leave_as_an_archive() {
    let s = scene();
    let trip = s.dir.path().join("Карпати");
    std::fs::create_dir_all(trip.join("день 1")).unwrap();
    std::fs::write(trip.join("день 1/гора.jpg"), noise(700_000)).unwrap();
    std::fs::write(trip.join("план.txt"), "вийти о 6:00").unwrap();
    let note = s.dir.path().join("note.txt");
    std::fs::write(&note, "привіт").unwrap();
    s.hub.offer([trip]);
    s.hub.offer([note]);
    let folder = s.hub.offered().into_iter().find(|i| i.folder).unwrap();
    assert_eq!((folder.kind, folder.size), ("folder", 700_000 + "вийти о 6:00".len() as u64));

    let list = |bytes: Vec<u8>| {
        let zip = s.dir.path().join("got.zip");
        std::fs::write(&zip, bytes).unwrap();
        let script = "import sys,zipfile as z; f=z.ZipFile(sys.argv[1]); assert f.testzip() is None; print('|'.join(f.namelist()))";
        let out = std::process::Command::new("python3").args(["-c", script]).arg(&zip).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    };
    let r = s.agent.get(s.url(&format!("out/{}/x.zip?save", folder.id))).call().unwrap();
    assert!(r.headers()["content-disposition"].to_str().unwrap().contains("UTF-8''%D0%9A%D0%B0%D1%80%D0%BF%D0%B0%D1%82%D0%B8.zip"));
    let length: usize = r.headers()["content-length"].to_str().unwrap().parse().unwrap();
    let bytes = r.into_body().into_with_config().limit(u64::MAX).read_to_vec().unwrap();
    assert_eq!(bytes.len(), length);
    assert_eq!(list(bytes), "Карпати/|Карпати/день 1/|Карпати/план.txt|Карпати/день 1/гора.jpg");
    s.wait("the end", |h| h.item(folder.id).unwrap().stage == Stage::Done);

    let (status, bytes) = s.get("all/%D0%9A%D1%80%D0%B0%D0%BF%D0%BB%D1%8F.zip?save");
    assert_eq!(status, 200);
    assert_eq!(list(bytes), "note.txt|Карпати/|Карпати/день 1/|Карпати/план.txt|Карпати/день 1/гора.jpg");
    s.wait("the end of all", |h| h.offered().iter().all(|i| i.stage == Stage::Done));
}

#[test]
fn progress_counts_the_whole_batch() {
    let s = scene();
    let about = |size: usize, count: usize, total: usize| format!("name=a.jpg&size={size}&batch=77&count={count}&total={total}");
    assert_eq!(s.hub.overview().progress(), None);
    s.put("aaaaaaaaaaaaaaaaaaaa", &about(100, 3, 400), &[1; 100]);
    let second = s.start_put("bbbbbbbbbbbbbbbbbbbb", &about(200, 3, 400), 200, &[2; 50]);
    s.wait("both", |h| h.overview().progress() == Some((150, 400)));
    drop(second);
}

#[test]
fn news_reach_the_phone() {
    let s = scene();
    let tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(8))).unwrap();
    write!(&tcp, "GET /d/{}/news?phone=p1&name=iPhone HTTP/1.1\r\nHost: x\r\n\r\n", s.token).unwrap();
    let mut lines = BufReader::new(&tcp).lines().map(Result::unwrap);
    let mut next = |event: &str| {
        let start = Instant::now();
        while lines.next().unwrap() != format!("event: {event}") {
            assert!(start.elapsed() < Duration::from_secs(10), "no {event}");
        }
        lines.next().unwrap().trim_start_matches("data: ").to_owned()
    };
    let first: Value = serde_json::from_str(&next("state")).unwrap();
    assert_eq!(first["files"], Value::Array(vec![]));
    assert_eq!(s.hub.overview().phones, ["iPhone"]);

    let file = s.dir.path().join("a.txt");
    std::fs::write(&file, "a").unwrap();
    s.hub.offer([file]);
    let then: Value = serde_json::from_str(&next("state")).unwrap();
    assert_eq!(then["files"][0]["name"], "a.txt");
    next("beat");

    // a new code sends everyone away
    s.hub.configure(|c| c.token = hub::random_token());
    next("expired");
    assert_eq!(s.get("").0, 403);
    s.agent.post(format!("http://127.0.0.1:{}/d/{}/leave?phone=p1", s.port, s.hub.config().token)).send_empty().unwrap();
    assert_eq!(s.hub.overview().phones.len(), 0);
}

/// A page can say goodbye and then stay after all.
#[test]
fn a_phone_that_stayed_counts_again() {
    let s = scene();
    let tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    write!(&tcp, "GET /d/{}/news?phone=p1&name=iPhone HTTP/1.1\r\nHost: x\r\n\r\n", s.token).unwrap();
    s.wait("the phone", |h| h.overview().phones == ["iPhone"]);
    s.agent.post(s.url("leave?phone=p1")).send_empty().unwrap();
    assert!(s.hub.overview().phones.is_empty());
    s.wait("its return", |h| h.overview().phones == ["iPhone"]);
}

#[test]
fn a_phone_that_left_is_noticed() {
    let s = scene();
    let tcp = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
    write!(&tcp, "GET /d/{}/news?phone=p1&name=iPad HTTP/1.1\r\nHost: x\r\n\r\n", s.token).unwrap();
    s.wait("the phone", |h| h.overview().phones == ["iPad"]);
    drop(tcp);
    s.wait("the silence", |h| h.overview().phones.is_empty());
    let before = *s.hub.changes().borrow();
    s.runtime.block_on(s.hub.tend());
    assert!(*s.hub.changes().borrow() > before, "the window has to hear about it");
}
