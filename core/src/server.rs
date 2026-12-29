//! What the phone talks to.

use crate::hub::{problem, Batch, Hub, Item, Upload};
use crate::words::{self, Language};
use crate::{names, net, zip};
use axum::body::Body;
use axum::extract::{ConnectInfo, Path, Query, RawPathParams, Request, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post, put};
use axum::serve::ListenerExt;
use axum::{Json, Router};
use bytes::{Bytes, BytesMut};
use futures_util::{Stream, StreamExt};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::io::{self, SeekFrom};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PIECE: usize = 256 * 1024;
/// News go out at most this often.
const BREATH: Duration = Duration::from_millis(150);
/// The phone can tell a quiet computer from a lost one.
const BEAT: Duration = Duration::from_secs(4);
/// A phone that stops sending without closing the connection.
const STALLED: Duration = Duration::from_secs(30);

type Shared = State<Arc<Hub>>;

#[derive(rust_embed::Embed)]
#[folder = "../ui/dist-phone"]
struct Page;

/// Takes the wanted port, or any free one when somebody else has it.
pub async fn bind(wanted: u16) -> io::Result<TcpListener> {
    let everywhere = |port| SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    match TcpListener::bind(everywhere(wanted)).await {
        Ok(listener) => Ok(listener),
        Err(_) => TcpListener::bind(everywhere(0)).await,
    }
}

/// Serves until the listener's task is dropped.
pub async fn serve(hub: Arc<Hub>, listener: TcpListener) {
    let listener = listener.tap_io(|tcp| {
        let _ = tcp.set_nodelay(true);
    });
    let _ = axum::serve(listener, routes(hub).into_make_service_with_connect_info::<SocketAddr>()).await;
}

fn routes(hub: Arc<Hub>) -> Router {
    let inside = Router::new()
        .route("/", get(index))
        .route("/news", get(news))
        .route("/ping", get(ping))
        .route("/leave", post(leave))
        .route("/in/{key}", put(receive).get(progress).delete(cancel))
        .route("/out/{id}", post(seen))
        .route("/out/{id}/{name}", get(send))
        .route("/all/{name}", get(send_all))
        .route("/{*file}", get(asset))
        .route_layer(middleware::from_fn_with_state(hub.clone(), invited));
    Router::new()
        // without the last slash the page would look for its parts elsewhere
        .route("/d/{token}", get(|Path(token): Path<String>| async move {
            ([(header::LOCATION, format!("/d/{token}/"))], StatusCode::PERMANENT_REDIRECT)
        }))
        .nest("/d/{token}/", inside)
        .route("/", get(uninvited))
        .fallback(any(|| async { StatusCode::NOT_FOUND }))
        .layer(middleware::from_fn(neighbours))
        .with_state(hub)
}

// -------------------------------------------------------------------- who may come in

async fn neighbours(ConnectInfo(peer): ConnectInfo<SocketAddr>, request: Request, next: Next) -> Response {
    if !net::is_local(peer.ip()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response
}

async fn invited(State(hub): Shared, params: RawPathParams, request: Request, next: Next) -> Response {
    let known = params.iter().any(|(name, value)| name == "token" && hub.is_invited(value));
    if known { next.run(request).await } else { uninvited(State(hub)).await }
}

fn way(language: Language) -> &'static str {
    if language.is_rtl() { "rtl" } else { "ltr" }
}

/// Seen when the code has been replaced, or by someone who only guessed the address.
async fn uninvited(State(hub): Shared) -> Response {
    let language = Language::of(&hub.config().language);
    let page = include_str!("uninvited.html")
        .replace("{language}", language.code())
        .replace("{way}", way(language))
        .replace("{title}", words::EXPIRED.text(language))
        .replace("{text}", words::EXPIRED_TEXT.text(language));
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'"),
    ];
    (StatusCode::FORBIDDEN, headers, page).into_response()
}

// -------------------------------------------------------------------- the page

const PAGE_POLICY: &str = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
    img-src 'self' data:; font-src 'self'; connect-src 'self' http:; manifest-src 'self'; base-uri 'none'; form-action 'none'; \
    frame-ancestors 'none'";

/// The page comes with its first news inside, so it is complete at once.
async fn index(State(hub): Shared) -> Response {
    let Some(page) = Page::get("phone.html") else { return StatusCode::NOT_FOUND.into_response() };
    let state = state(&hub).to_string().replace('<', "\\u003c");
    let language = Language::of(&hub.config().language);
    let page = String::from_utf8_lossy(&page.data)
        .replace("lang=\"en\" dir=\"ltr\"", &format!("lang=\"{}\" dir=\"{}\"", language.code(), way(language)))
        .replace("<!--state-->", &format!("<script id=\"state\" type=\"application/json\">{state}</script>"));
    let headers = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8"),
        (header::CACHE_CONTROL, "no-store"),
        (header::CONTENT_SECURITY_POLICY, PAGE_POLICY),
    ];
    (headers, page).into_response()
}

#[derive(Deserialize)]
struct Asset {
    file: String,
}

async fn asset(Path(Asset { file }): Path<Asset>) -> Response {
    let Some(found) = Page::get(&file).filter(|_| file != "phone.html") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let kind = match file.rsplit('.').next() {
        Some("webmanifest") => "application/manifest+json".into(),
        _ => mime_guess::from_path(&file).first_or_octet_stream().to_string(),
    };
    // names in assets/ carry a hash of the contents
    let cache = if file.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let headers = [(header::CONTENT_TYPE, kind), (header::CACHE_CONTROL, cache.into())];
    (headers, Body::from(found.data.into_owned())).into_response()
}

/// Asked across addresses: does the computer answer to its name?
async fn ping() -> impl IntoResponse {
    ([(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"), (header::CACHE_CONTROL, "no-store")], "ok")
}

// -------------------------------------------------------------------- news

fn state(hub: &Hub) -> Value {
    let c = hub.config();
    json!({
        "computer": c.computer,
        "language": c.language,
        "host": c.host,
        "port": c.port,
        "aside": c.aside,
        "files": hub.offered(),
    })
}

#[derive(Deserialize)]
struct Who {
    phone: String,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct Token {
    token: String,
}

async fn news(
    State(hub): Shared,
    Path(Token { token }): Path<Token>,
    Query(who): Query<Who>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = async_stream::stream! {
        let here = hub.listen(&who.phone, &who.name);
        let mut changes = hub.changes();
        let mut last = String::new();
        loop {
            if !hub.is_invited(&token) {
                yield Ok(Event::default().event("expired").data("-"));
                return;
            }
            changes.mark_unchanged();
            let now = state(&hub).to_string();
            if now != last {
                yield Ok(Event::default().event("state").data(&now));
                last = now;
            }
            tokio::time::sleep(BREATH).await;
            tokio::select! {
                changed = changes.changed() => if changed.is_err() { return },
                _ = tokio::time::sleep(BEAT) => here.renew(),
            }
        }
    };
    Sse::new(stream).keep_alive(KeepAlive::new().interval(BEAT).event(Event::default().event("beat").data("-")))
}

async fn leave(State(hub): Shared, Query(who): Query<Who>) -> StatusCode {
    hub.leave(&who.phone);
    StatusCode::NO_CONTENT
}

// -------------------------------------------------------------------- from the phone

#[derive(Deserialize)]
struct Key {
    key: String,
}

#[derive(Deserialize)]
struct Arrival {
    name: String,
    size: u64,
    /// Milliseconds since 1970, as JavaScript counts.
    #[serde(default)]
    modified: u64,
    #[serde(default)]
    at: u64,
    /// The batch it belongs to: its number, how many files and bytes.
    #[serde(default)]
    batch: u32,
    #[serde(default)]
    count: u32,
    #[serde(default)]
    total: u64,
}

fn standing(hub: &Hub, upload: &Upload, done: bool) -> Response {
    Json(json!({ "received": hub.received(upload), "done": done })).into_response()
}

fn refusal(code: &str) -> Response {
    (StatusCode::INSUFFICIENT_STORAGE, Json(json!({ "error": code }))).into_response()
}

fn stopped() -> Response {
    (StatusCode::GONE, Json(json!({ "error": "stopped" }))).into_response()
}

async fn progress(State(hub): Shared, Path(Key { key }): Path<Key>) -> Response {
    match hub.upload(&key) {
        Some(upload) => {
            // a request that is still alive makes way for the next one
            upload.turn.send_modify(|n| *n += 1);
            let done = upload.file.lock().await.is_none();
            standing(&hub, &upload, done)
        }
        None if hub.is_stopped(&key) => stopped(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn cancel(State(hub): Shared, Path(Key { key }): Path<Key>) -> StatusCode {
    hub.abandon(&key, None).await;
    StatusCode::NO_CONTENT
}

/// A phone sees an answer only after it has sent everything it was going to.
async fn hear_out<T, E>(mut body: impl Stream<Item = Result<T, E>> + Unpin, answer: Response) -> Response {
    let rest = async { while let Some(Ok(_)) = body.next().await {} };
    let _ = tokio::time::timeout(STALLED, rest).await;
    answer
}

async fn receive(
    State(hub): Shared,
    Path(Key { key }): Path<Key>,
    Query(arrival): Query<Arrival>,
    request: Request,
) -> Response {
    let mut body = request.into_body().into_data_stream();
    if key.len() < 16 || key.len() > 64 {
        return hear_out(body, StatusCode::BAD_REQUEST.into_response()).await;
    }
    if hub.is_stopped(&key) {
        return hear_out(body, stopped()).await;
    }
    if arrival.at > 0 && hub.upload(&key).is_none() {
        // the beginning is gone, so start again
        return hear_out(body, StatusCode::NOT_FOUND.into_response()).await;
    }
    let modified = (arrival.modified > 0).then(|| UNIX_EPOCH + Duration::from_millis(arrival.modified));
    let batch = Batch { id: arrival.batch, count: arrival.count.max(1), size: arrival.total.max(arrival.size) };
    let upload = match hub.open(&key, &arrival.name, arrival.size, modified, batch).await {
        Ok(upload) => upload,
        Err(e) => return hear_out(body, refusal(problem(&e))).await,
    };
    let mut turn = upload.turn.subscribe();
    upload.turn.send_modify(|n| *n += 1);
    turn.mark_unchanged();

    let mut slot = upload.file.lock().await;
    let Some(file) = slot.as_mut() else {
        drop(slot);
        return hear_out(body, standing(&hub, &upload, true)).await;
    };
    if hub.received(&upload) != arrival.at {
        let now = Json(json!({ "received": hub.received(&upload), "done": false }));
        drop(slot);
        return hear_out(body, (StatusCode::CONFLICT, now).into_response()).await;
    }

    hub.advance(&upload, 0);
    let mut written = arrival.at;
    let outcome: Result<bool, io::Error> = loop {
        let piece = tokio::select! {
            piece = tokio::time::timeout(STALLED, body.next()) => piece,
            _ = turn.changed() => break Ok(false),
        };
        let Ok(Some(piece)) = piece else { break Ok(true) };
        let Ok(piece) = piece else { break Ok(true) }; // the connection broke
        written += piece.len() as u64;
        if written > upload.size {
            break Err(io::ErrorKind::InvalidData.into());
        }
        if let Err(e) = file.write_all(&piece).await {
            break Err(e);
        }
        hub.advance(&upload, piece.len() as u64);
    };
    let outcome = match outcome {
        Ok(on) => file.flush().await.map(|()| on),
        Err(e) => Err(e),
    };

    let error = match outcome {
        Ok(_) if written == upload.size => {
            let file = slot.take().expect("checked above");
            match hub.finish(&upload, file).await {
                Ok(_) => return standing(&hub, &upload, true),
                Err(e) => e,
            }
        }
        Ok(true) => {
            hub.pause(&upload);
            return standing(&hub, &upload, false);
        }
        Ok(false) if hub.is_stopped(&key) => return stopped(),
        Ok(false) => return standing(&hub, &upload, false),
        Err(e) => e,
    };
    drop(slot);
    hub.abandon(&key, Some(problem(&error))).await;
    hear_out(body, refusal(problem(&error))).await
}

// -------------------------------------------------------------------- to the phone

#[derive(Deserialize)]
struct Wanted {
    id: u64,
}

#[derive(Deserialize)]
struct How {
    /// Present when the file is to be kept, not just looked at.
    save: Option<String>,
}

/// The phone stays on its page and learns from the news what went wrong.
fn nothing() -> Response {
    StatusCode::NO_CONTENT.into_response()
}

const PLAIN: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

fn attachment(name: &str) -> HeaderValue {
    let simple: String =
        name.chars().map(|c| if matches!(c, ' '..='~') && !matches!(c, '"' | '\\' | '%') { c } else { '_' }).collect();
    let text = format!("attachment; filename=\"{simple}\"; filename*=UTF-8''{}", utf8_percent_encode(name, PLAIN));
    HeaderValue::from_str(&text).unwrap_or(HeaderValue::from_static("attachment"))
}

/// "bytes=10-20", "bytes=10-", "bytes=-5" -> first and one past the last.
fn range(headers: &HeaderMap, size: u64) -> Option<Result<(u64, u64), ()>> {
    let text = headers.get(header::RANGE)?.to_str().ok()?.strip_prefix("bytes=")?;
    if text.contains(',') {
        return None; // the whole file is a valid answer too
    }
    let (from, to) = text.split_once('-')?;
    let (start, end) = match (from.parse::<u64>(), to.parse::<u64>()) {
        (Ok(a), Ok(b)) if a <= b => (a, b.saturating_add(1).min(size)),
        (Ok(a), Err(_)) if to.is_empty() => (a, size),
        (Err(_), Ok(n)) if from.is_empty() => (size.saturating_sub(n), size),
        _ => return None,
    };
    Some(if start < end { Ok((start, end)) } else { Err(()) })
}

/// One request that takes a file, or a part of it.
struct Hand {
    hub: Arc<Hub>,
    id: u64,
    at: u64,
}

impl Hand {
    fn new(hub: &Arc<Hub>, id: u64, at: u64) -> Self {
        hub.taking(id, at);
        Self { hub: hub.clone(), id, at }
    }
    fn moved(&mut self, bytes: u64) {
        self.hub.handed(self.id, self.at, self.at + bytes);
        self.at += bytes;
    }
}

impl Drop for Hand {
    fn drop(&mut self) {
        self.hub.let_go(self.id);
    }
}

/// Follows a file on its way into an archive; dropped early, the file is on offer again.
struct Departure {
    hub: Arc<Hub>,
    id: u64,
    moved: u64,
    gone: bool,
}

impl Departure {
    fn new(hub: &Arc<Hub>, id: u64) -> Self {
        Self { hub: hub.clone(), id, moved: 0, gone: false }
    }
    fn moved(&mut self, bytes: u64) {
        self.moved += bytes;
        self.hub.sending(self.id, self.moved);
    }
    fn gone(&mut self) {
        self.gone = true;
        self.hub.sent(self.id);
    }
}

impl Drop for Departure {
    fn drop(&mut self) {
        if !self.gone {
            self.hub.interrupted(self.id);
        }
    }
}

async fn send(
    State(hub): Shared,
    Path(Wanted { id }): Path<Wanted>,
    Query(how): Query<How>,
    headers: HeaderMap,
) -> Response {
    let Some(item) = hub.offered().into_iter().find(|i| i.id == id) else { return nothing() };
    if item.folder {
        let name = format!("{}.zip", item.name);
        return archive(hub, vec![item], name).await;
    }
    match send_file(&hub, &item, how.save.is_some(), &headers).await {
        Ok(response) => response,
        Err(e) => {
            hub.fail(id, problem(&e));
            nothing()
        }
    }
}

/// A photo opened on the phone has got there, whichever way it is kept.
async fn seen(State(hub): Shared, Path(Wanted { id }): Path<Wanted>) -> StatusCode {
    if hub.offered().iter().any(|i| i.id == id) {
        hub.sent(id);
    }
    StatusCode::NO_CONTENT
}

async fn send_file(hub: &Arc<Hub>, item: &Item, save: bool, headers: &HeaderMap) -> io::Result<Response> {
    let mut file = tokio::fs::File::open(&item.path).await?;
    let meta = file.metadata().await?;
    if !meta.is_file() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let size = meta.len();
    let stamp = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let tag = format!("\"{}-{size}-{stamp}\"", item.id);

    let same = headers.get(header::IF_RANGE).is_none_or(|v| v.as_bytes() == tag.as_bytes());
    let part = if same { range(headers, size) } else { None };
    let (start, end) = match part {
        Some(Err(())) => {
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{size}"))]).into_response())
        }
        Some(Ok(part)) => part,
        None => (0, size),
    };
    file.seek(SeekFrom::Start(start)).await?;

    let mut hand = save.then(|| Hand::new(hub, item.id, start));
    if save && size == 0 {
        hub.sent(item.id); // there is nothing to wait for
    }
    let body = async_stream::try_stream! {
        let mut file = file.take(end - start);
        let mut left = end - start;
        let mut buffer = BytesMut::new();
        while left > 0 {
            buffer.reserve(PIECE.min(left as usize));
            let n = file.read_buf(&mut buffer).await?;
            if n == 0 {
                Err::<(), io::Error>(io::ErrorKind::UnexpectedEof.into())?;
            }
            left -= n as u64;
            if let Some(hand) = &mut hand {
                hand.moved(n as u64); // counted before it goes: nothing after the last piece is ever asked for
            }
            yield buffer.split().freeze();
        }
    };

    let mut response = body_response(body, end - start);
    let out = response.headers_mut();
    let kind = mime_guess::from_path(&item.name).first_or_octet_stream().to_string();
    out.insert(header::CONTENT_TYPE, HeaderValue::from_str(&kind).unwrap_or(HeaderValue::from_static("application/octet-stream")));
    out.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    out.insert(header::ETAG, HeaderValue::from_str(&tag).expect("only digits"));
    out.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=3600"));
    // a page or a drawing from the computer must not act as a part of this one
    out.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'; style-src 'unsafe-inline'"));
    if save {
        out.insert(header::CONTENT_DISPOSITION, attachment(&item.name));
    }
    if part.is_some() {
        out.insert(header::CONTENT_RANGE, HeaderValue::from_str(&format!("bytes {start}-{}/{size}", end - 1)).expect("only digits"));
        *response.status_mut() = StatusCode::PARTIAL_CONTENT;
    }
    Ok(response)
}

fn body_response(body: impl Stream<Item = io::Result<Bytes>> + Send + 'static, length: u64) -> Response {
    let mut response = Response::new(Body::from_stream(body));
    response.headers_mut().insert(header::CONTENT_LENGTH, length.into());
    response
}

async fn send_all(State(hub): Shared, Path((_, name)): Path<(String, String)>) -> Response {
    let items = hub.offered();
    if items.is_empty() {
        return nothing();
    }
    archive(hub, items, name).await
}

async fn archive(hub: Arc<Hub>, items: Vec<Item>, name: String) -> Response {
    let mut roots = Vec::new();
    for item in &items {
        match tokio::fs::metadata(&item.path).await {
            Ok(_) => roots.push((item.id, item.path.clone(), item.name.clone())),
            Err(e) => hub.fail(item.id, problem(&e)),
        }
    }
    let ids: Vec<u64> = roots.iter().map(|r| r.0).collect();
    let gathered = tokio::task::spawn_blocking(move || {
        let entries = zip::gather_all(&roots)?;
        let length = zip::length(&entries);
        Ok::<_, io::Error>((entries, length))
    })
    .await;
    let Ok(Ok((entries, length))) = gathered else { return nothing() };
    if ids.is_empty() {
        return nothing();
    }

    let body = async_stream::try_stream! {
        // half an archive is worth nothing, so nothing counts as sent before the end
        let mut departures: Vec<Departure> = Vec::new();
        let mut left = length;
        let mut pieces = std::pin::pin!(zip::stream(entries));
        while let Some(piece) = pieces.next().await {
            let zip::Piece { bytes, owner } = piece?;
            if let Some((id, n)) = owner {
                if departures.last().is_none_or(|d| d.id != id) {
                    departures.push(Departure::new(&hub, id));
                }
                departures.last_mut().expect("just added").moved(n);
            }
            left -= bytes.len() as u64;
            if left == 0 {
                departures.iter_mut().for_each(Departure::gone);
                ids.iter().for_each(|id| hub.sent(*id)); // empty files and folders too
            }
            yield bytes;
        }
    };
    let mut response = body_response(body, length);
    let headers = response.headers_mut();
    headers.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    headers.insert(header::CONTENT_DISPOSITION, attachment(&names::clean(&name)));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(range_header: &str, size: u64) -> Option<Result<(u64, u64), ()>> {
        let mut headers = HeaderMap::new();
        headers.insert(header::RANGE, range_header.parse().unwrap());
        range(&headers, size)
    }

    #[test]
    fn ranges() {
        assert_eq!(asked("bytes=0-1", 100), Some(Ok((0, 2))));
        assert_eq!(asked("bytes=10-", 100), Some(Ok((10, 100))));
        assert_eq!(asked("bytes=-5", 100), Some(Ok((95, 100))));
        assert_eq!(asked("bytes=-500", 100), Some(Ok((0, 100))));
        assert_eq!(asked("bytes=90-900", 100), Some(Ok((90, 100))));
        assert_eq!(asked("bytes=100-", 100), Some(Err(())));
        assert_eq!(asked("bytes=5-1", 100), None);
        assert_eq!(asked("bytes=0-1,5-6", 100), None);
        assert_eq!(asked("items=0-1", 100), None);
    }

    #[test]
    fn names_survive_the_header() {
        assert_eq!(
            attachment("Звіт \"5\".pdf").to_str().unwrap(),
            "attachment; filename=\"____ _5_.pdf\"; filename*=UTF-8''%D0%97%D0%B2%D1%96%D1%82%20%225%22.pdf"
        );
    }
}
