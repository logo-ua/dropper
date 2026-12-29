//! Everything the interface can ask for.

use crate::family;
use crate::firewall::{self, Firewall};
use crate::settings::Settings;
use crate::{reveal, system, Core, Snapshot};
use kraplia_core::{hub::random_token, Stage, Way};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Serialize)]
pub struct Failure {
    code: &'static str,
    message: String,
}

impl Failure {
    pub fn new(code: &'static str, message: impl ToString) -> Self {
        Self { code, message: message.to_string() }
    }
}

pub type Reply<T> = Result<T, Failure>;

#[derive(Serialize)]
pub struct Boot {
    version: String,
    settings: Settings,
    state: Snapshot,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Reply<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Failure::new("internal", e))
}

#[tauri::command(async)]
pub fn boot(app: AppHandle, core: State<'_, Core>) -> Boot {
    // the first thing it shows must not be that there is no network
    if core.snapshot().addresses.is_empty() {
        core.look_around();
    }
    Boot { version: app.package_info().version.to_string(), settings: core.settings(), state: core.snapshot() }
}

/// The first picture is on screen: now the window can appear without a flash.
#[tauri::command(async)]
pub fn painted(app: AppHandle) {
    reveal(&app);
}

// -------------------------------------------------------------------- to the phone

#[tauri::command]
pub async fn pick_files(app: AppHandle, window: WebviewWindow) -> Reply<usize> {
    blocking(move || {
        let files = app.dialog().file().set_parent(&window).blocking_pick_files().unwrap_or_default();
        app.state::<Core>().hub.offer(files.into_iter().filter_map(|f| f.into_path().ok()))
    })
    .await
}

/// Files copied in Explorer.
#[tauri::command]
pub async fn paste(app: AppHandle) -> Reply<usize> {
    blocking(move || {
        let files = arboard::Clipboard::new().and_then(|mut c| c.get().file_list()).unwrap_or_default();
        app.state::<Core>().hub.offer(files)
    })
    .await
}

// -------------------------------------------------------------------- the list

fn cannot_open(e: impl ToString) -> Failure {
    Failure::new("open_failed", e)
}

/// Only what is whole: a sent file, or one that has arrived.
fn locate(core: &Core, id: u64) -> Reply<PathBuf> {
    core.hub
        .item(id)
        .filter(|i| i.way == Way::Out || i.stage == Stage::Done)
        .map(|i| i.path)
        .filter(|p| p.exists())
        .ok_or_else(|| cannot_open("missing"))
}

#[tauri::command]
pub async fn open_item(app: AppHandle, id: u64) -> Reply<()> {
    blocking(move || {
        let path = locate(&app.state::<Core>(), id)?;
        if kraplia_core::names::runs_code(&path.to_string_lossy()) {
            return tauri_plugin_opener::reveal_item_in_dir(path).map_err(cannot_open);
        }
        tauri_plugin_opener::open_path(path, None::<&str>).map_err(cannot_open)
    })
    .await?
}

#[tauri::command]
pub async fn reveal_item(app: AppHandle, id: u64) -> Reply<()> {
    blocking(move || {
        tauri_plugin_opener::reveal_item_in_dir(locate(&app.state::<Core>(), id)?).map_err(cannot_open)
    })
    .await?
}

#[tauri::command]
pub async fn dismiss(app: AppHandle, id: u64) -> Reply<()> {
    let hub = app.state::<Core>().hub.clone();
    hub.dismiss(id).await;
    Ok(())
}

#[tauri::command(async)]
pub fn clear(core: State<'_, Core>) {
    core.hub.clear_finished();
}

#[tauri::command(async)]
pub fn open_inbox(core: State<'_, Core>) -> Reply<()> {
    let folder = PathBuf::from(core.settings().folder);
    std::fs::create_dir_all(&folder).map_err(cannot_open)?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(cannot_open)
}

// -------------------------------------------------------------------- settings

#[tauri::command]
pub async fn pick_folder(app: AppHandle, window: WebviewWindow, current: String) -> Reply<Option<String>> {
    blocking(move || {
        let mut dialog = app.dialog().file().set_parent(&window);
        if Path::new(&current).is_dir() {
            dialog = dialog.set_directory(&current);
        }
        dialog
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok())
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command(async)]
pub fn save_settings(app: AppHandle, settings: Settings) -> Reply<Settings> {
    if settings.folder != app.state::<Core>().settings().folder && !system::can_write(Path::new(&settings.folder)) {
        return Err(Failure::new("folder_failed", &settings.folder));
    }
    crate::apply_settings(&app, settings).map_err(|e| Failure::new("internal", e))
}

#[tauri::command(async)]
pub fn new_code(core: State<'_, Core>) -> Reply<()> {
    let token = random_token();
    core.remember(|m| m.token = token.clone()).map_err(|e| Failure::new("internal", e))?;
    core.hub.configure(|c| c.token = token);
    Ok(())
}

/// Puts another of the computer's addresses into the code, and keeps to that
/// adapter from now on.
#[tauri::command(async)]
pub fn use_address(core: State<'_, Core>, ip: &str) -> Reply<()> {
    core.choose_address(ip).map_err(|e| Failure::new("internal", e))
}

// -------------------------------------------------------------------- the firewall

#[tauri::command]
pub async fn firewall() -> Reply<Firewall> {
    blocking(firewall::check).await
}

#[tauri::command]
pub async fn allow_phones() -> Reply<Firewall> {
    blocking(|| match firewall::ask() {
        Ok(true) => Ok(firewall::check()),
        Ok(false) => Err(Failure::new("not_allowed", "")),
        Err(e) => Err(Failure::new("internal", e)),
    })
    .await?
}

#[tauri::command(async)]
pub fn open_licenses(app: AppHandle) -> Reply<()> {
    let file =
        app.path().resolve("licenses.txt", tauri::path::BaseDirectory::Resource).map_err(cannot_open)?;
    tauri_plugin_opener::open_path(file, None::<&str>).map_err(cannot_open)
}

/// The places of the maker, by name.
#[tauri::command(async)]
pub fn visit(what: String) -> Reply<()> {
    match family::address(&what) {
        Some(address) => tauri_plugin_opener::open_url(address, None::<&str>).map_err(cannot_open),
        None => Err(Failure::new("open_failed", what)),
    }
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
