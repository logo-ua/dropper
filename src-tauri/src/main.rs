#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod family;
mod firewall;
mod page;
mod settings;
mod system;
mod words;

use kraplia_core::{hub, names, server, Address, Beacon, Config, Hub, Overview};
use serde::Serialize;
use settings::{Memory, Saved, Settings};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::window::{Color, ProgressBarState, ProgressBarStatus};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, RunEvent, Theme, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_window_state::StateFlags;
use tokio::sync::Notify;
use words::{Language, Words};

pub struct Core {
    pub hub: Arc<Hub>,
    saved: Mutex<Saved>,
    file: PathBuf,
    addresses: Mutex<Vec<Address>>,
    /// Something outside the hub has changed that the window shows.
    changed: Notify,
    /// The window is wanted. It may still be on its way, or down on the taskbar.
    visible: AtomicBool,
    /// It is being made or taken away just now.
    turning: AtomicBool,
    down: AtomicBool,
    /// Rings when somebody looks at the window again.
    up: Notify,
    beacon: Mutex<Option<Beacon>>,
}

/// What the window shows.
#[derive(Serialize)]
pub struct Snapshot {
    #[serde(flatten)]
    overview: Overview,
    url: Option<String>,
    addresses: Vec<Address>,
    ip: Option<String>,
}

impl Core {
    pub fn settings(&self) -> Settings {
        self.saved.lock().unwrap().settings.clone()
    }

    fn memory(&self) -> Memory {
        self.saved.lock().unwrap().memory.clone()
    }

    pub fn remember(&self, change: impl FnOnce(&mut Memory)) -> std::io::Result<()> {
        let mut saved = self.saved.lock().unwrap();
        change(&mut saved.memory);
        saved.save(&self.file)
    }

    fn language(&self) -> Language {
        Language::of(&self.saved.lock().unwrap().settings.language)
    }

    fn is_seen(&self) -> bool {
        self.visible.load(Relaxed) && !self.down.load(Relaxed)
    }

    /// The window goes down on the taskbar or comes up from it.
    fn lower(&self, app: &AppHandle, down: bool) {
        if self.down.swap(down, Relaxed) == down {
            return;
        }
        if down {
            page::unseen(app, page::rest);
        } else {
            page::seen(app);
            self.look();
        }
    }

    /// Which networks there are now. Asking takes a while, and only the window shows it.
    pub fn look_around(&self) {
        let now = kraplia_core::addresses();
        let mut known = self.addresses.lock().unwrap();
        if *known != now {
            *known = now;
            drop(known);
            self.changed.notify_one();
        }
    }

    /// Somebody looks at the window: it wants to know whatever happened meanwhile.
    fn look(&self) {
        self.changed.notify_one();
        self.up.notify_one();
    }

    /// The adapter picked by hand, or the best guess.
    fn address(&self) -> Option<Address> {
        let wanted = self.memory().network;
        let all = self.addresses.lock().unwrap();
        all.iter().find(|a| a.name == wanted).or_else(|| all.first()).cloned()
    }

    pub fn choose_address(&self, ip: &str) -> std::io::Result<()> {
        let name = self.addresses.lock().unwrap().iter().find(|a| a.ip.to_string() == ip).map(|a| a.name.clone());
        self.remember(|m| m.network = name.unwrap_or_default())?;
        self.changed.notify_one();
        Ok(())
    }

    pub fn snapshot(&self) -> Snapshot {
        let config = self.hub.config();
        let ip = self.address().map(|a| a.ip.to_string());
        Snapshot {
            overview: self.hub.overview(),
            // until the server has its port there is nothing to scan
            url: ip.as_ref().filter(|_| config.port != 0).map(|ip| format!("http://{ip}:{}/d/{}/", config.port, config.token)),
            addresses: self.addresses.lock().unwrap().clone(),
            ip,
        }
    }
}

// -------------------------------------------------------------------- window

/// Makes the window. The page in it is by far the heaviest part of the program, so
/// it is there only while somebody needs it: files come and go without it.
fn build(app: &AppHandle) -> tauri::Result<()> {
    let about = app.config().app.windows[0].clone();
    let number = page::begin();
    let window = WebviewWindowBuilder::from_config(app, &about)?.build()?;
    // always dark; this colour is seen for an instant when the window opens or grows
    let _ = window.set_theme(Some(Theme::Dark));
    let _ = window.set_background_color(Some(Color(0x03, 0x06, 0x0a, 0xff)));
    // if the page never reports back, a blank window is still better than none
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(6));
        if app.state::<Core>().turning.load(Relaxed) && page::is_still(number) {
            reveal(&app);
        }
    });
    Ok(())
}

/// Makes the window or says why it does not come. The icon by the clock is there in any case, and with it another try.
fn open(app: &AppHandle) {
    if let Err(e) = page::insist(app, || build(app)) {
        let core = app.state::<Core>();
        core.visible.store(false, Relaxed);
        core.turning.store(false, Relaxed);
        let language = core.language();
        page::cannot("DROPPER", words::NO_WINDOW.text(language), &e, language.is_rtl());
    }
}

/// Somebody wants the window.
pub fn show(app: &AppHandle) {
    let core = app.state::<Core>();
    core.visible.store(true, Relaxed);
    core.up.notify_one();
    if core.turning.swap(true, Relaxed) {
        return; // it comes as soon as it is painted
    }
    if app.get_webview_window("main").is_some() {
        return reveal(app);
    }
    let app = app.clone();
    // in its own thread the window would wait for itself forever
    std::thread::spawn(move || open(&app));
}

/// It is ready to be seen.
pub fn reveal(app: &AppHandle) {
    let core = app.state::<Core>();
    core.turning.store(false, Relaxed);
    core.visible.store(true, Relaxed);
    core.down.store(false, Relaxed);
    page::seen(app);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    core.look();
}

fn hide(app: &AppHandle) {
    let core = app.state::<Core>();
    core.visible.store(false, Relaxed);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
    page::unseen(app, let_go);
    if !core.memory().background_told {
        let _ = core.remember(|m| m.background_told = true);
        let language = core.language();
        notify(app, words::STILL_TITLE.text(language), words::STILL_TEXT.text(language));
    }
}

/// Nobody came back, so the page goes, and a good deal of memory with it.
fn let_go(app: &AppHandle) {
    let core = app.state::<Core>();
    if core.turning.swap(true, Relaxed) {
        return;
    }
    if let Some(window) = app.get_webview_window("main").filter(|_| !core.visible.load(Relaxed)) {
        let _ = window.destroy();
        for _ in 0..200 {
            if app.get_webview_window("main").is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    core.turning.store(false, Relaxed);
    if core.visible.load(Relaxed) {
        show(app); // somebody came back at the very last moment
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

/// Files handed over by "Send to" or dropped on the program's icon.
fn files(args: impl IntoIterator<Item = String>, folder: &Path) -> Vec<PathBuf> {
    args.into_iter().filter(|a| !a.starts_with("--")).map(|a| folder.join(a)).filter(|p| p.exists()).collect()
}

fn offer(app: &AppHandle, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    let hub = app.state::<Core>().hub.clone();
    // a big folder takes a while to look through
    std::thread::spawn(move || hub.offer(paths));
}

// -------------------------------------------------------------------- tray

fn tray_menu(app: &AppHandle, language: Language) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let item = |id: &str, words: Words| MenuItemBuilder::with_id(id, words.text(language)).build(app);
    MenuBuilder::new(app)
        .item(&item("show", words::SHOW_APP)?)
        .item(&item("inbox", words::INBOX)?)
        .separator()
        .item(&item("quit", words::QUIT)?)
        .build()
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let language = app.state::<Core>().language();
    TrayIconBuilder::with_id("main")
        .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray.png"))?)
        .tooltip("DROPPER")
        .menu(&tray_menu(app, language)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show(app),
            "inbox" => {
                let _ = commands::open_inbox(app.state::<Core>());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

// -------------------------------------------------------------------- news

/// Tells the window and the taskbar whenever something changes, but not more
/// often than the eye can follow.
async fn pass_news_on(app: AppHandle) {
    let core = app.state::<Core>();
    let mut changes = core.hub.changes();
    let mut shown = None;
    loop {
        changes.mark_unchanged();
        let now = core.snapshot();
        let progress = now.overview.progress().map(|(moved, size)| moved * 100 / size);
        if progress != shown {
            shown = progress;
            if let Some(window) = app.get_webview_window("main") {
                let status = if progress.is_some() { ProgressBarStatus::Normal } else { ProgressBarStatus::None };
                let _ = window.set_progress_bar(ProgressBarState { status: Some(status), progress });
            }
        }
        if core.is_seen() {
            let _ = app.emit("state", &now);
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
        tokio::select! {
            changed = changes.changed() => if changed.is_err() { return },
            _ = core.changed.notified() => {}
        }
    }
}

/// A batch of files from the phone is complete.
fn arrived(app: &AppHandle, batch: &[PathBuf]) {
    let names: Vec<String> =
        batch.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).collect();
    for path in batch.iter().filter(|p| names::runs_code(&p.to_string_lossy())) {
        system::mark_from_web(path);
    }
    let core = app.state::<Core>();
    if !core.settings().notify || is_looked_at(app) {
        return;
    }
    let (title, body) = announcement(&names, core.language());
    notify(app, &title, &body);
}

/// Whoever has the window in front of them needs no notice.
fn is_looked_at(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false))
}

fn announcement(names: &[String], language: Language) -> (String, String) {
    if let [name] = names {
        return (words::N_FILE.text(language).into(), name.clone());
    }
    let n = names.len();
    let title = words::N_FILES.many(language, n as u64);
    let mut body = names.iter().take(3).cloned().collect::<Vec<_>>().join(", ");
    if n > 3 {
        body.push('…');
    }
    (title, body)
}

// -------------------------------------------------------------------- settings

pub fn apply_settings(app: &AppHandle, mut new: Settings) -> std::io::Result<Settings> {
    let core = app.state::<Core>();
    let old = core.settings();
    new.tidy();
    if new.autostart != old.autostart && system::set_autostart(new.autostart).is_err() {
        new.autostart = old.autostart;
    }
    {
        let mut saved = core.saved.lock().unwrap();
        saved.settings = new.clone();
        saved.save(&core.file)?;
    }
    core.hub.configure(|c| {
        c.folder = new.folder.clone().into();
        c.language = new.language.clone();
    });
    if new.language != old.language {
        family::remember("DROPPER", &new.language);
        if let (Some(tray), Ok(menu)) = (app.tray_by_id("main"), tray_menu(app, core.language())) {
            let _ = tray.set_menu(Some(menu));
        }
    }
    Ok(new)
}

// -------------------------------------------------------------------- start

/// Opens the doors. The second one is for pages opened from the Home Screen.
async fn start_server(app: AppHandle) {
    let core = app.state::<Core>();
    let wanted = core.memory().port;
    let (Ok(first), Ok(second)) = (server::bind(wanted).await, server::bind(wanted.saturating_add(1)).await) else {
        return;
    };
    let port = |l: &tokio::net::TcpListener| l.local_addr().map_or(0, |a| a.port());
    let (port, aside) = (port(&first), port(&second));
    tauri::async_runtime::spawn(server::serve(core.hub.clone(), first));
    tauri::async_runtime::spawn(server::serve(core.hub.clone(), second));
    core.hub.configure(|c| {
        c.port = port;
        c.aside = aside;
    });
    let config = core.hub.config();
    let beacon = tauri::async_runtime::spawn_blocking(move || Beacon::light(&config.host, &config.computer, port)).await;
    *core.beacon.lock().unwrap() = beacon.ok().flatten();
}

/// Looks after what changes by itself: the network and the need to stay awake.
fn keep_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let core = app.state::<Core>();
        let mut changes = core.hub.changes();
        let mut awake = false;
        let mut looked: Option<Instant> = None;
        loop {
            changes.mark_unchanged();
            if !core.is_seen() {
                looked = None;
            } else if looked.is_none_or(|t| t.elapsed() > Duration::from_millis(3900)) {
                core.look_around();
                looked = Some(Instant::now());
            }
            let busy = core.hub.is_moving();
            if busy != awake {
                awake = busy;
                system::keep_awake(awake);
            }
            tauri::async_runtime::block_on(async {
                core.hub.tend().await;
                // with nobody around there is nothing to look after until somebody comes
                let pause = Duration::from_secs(if core.is_seen() || !core.hub.is_alone() { 1 } else { 600 });
                tokio::select! {
                    _ = tokio::time::sleep(pause) => {}
                    _ = changes.changed(), if pause.as_secs() > 1 => {}
                    _ = core.up.notified() => {}
                }
            });
        }
    });
}

/// The installer asks a running program to leave before it changes its files.
const LEAVE: &str = "--quit";

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().any(|a| a == LEAVE) {
        std::process::exit(0); // there was nobody to ask
    }
    let data = app.path().app_local_data_dir()?;
    std::fs::create_dir_all(&data)?;
    let file = data.join("settings.json");
    let downloads = app.path().download_dir().or_else(|_| app.path().home_dir())?;
    let saved = Saved::load(&file, &downloads);
    let _ = saved.save(&file);

    let folder = PathBuf::from(&saved.settings.folder);
    hub::sweep(&folder);
    let (hub, mut arrivals) = Hub::new(Config {
        token: saved.memory.token.clone(),
        folder,
        computer: gethostname::gethostname().to_string_lossy().trim_end_matches(".local").to_owned(),
        language: saved.settings.language.clone(),
        host: saved.memory.host.clone(),
        port: 0,
        aside: 0,
    });

    let args: Vec<String> = std::env::args().skip(1).collect();
    let hidden = args.iter().any(|a| a == "--hidden");
    app.manage(Core {
        hub,
        saved: Mutex::new(saved),
        file,
        addresses: Mutex::default(),
        changed: Notify::new(),
        visible: AtomicBool::new(!hidden),
        turning: AtomicBool::new(!hidden),
        down: AtomicBool::new(false),
        up: Notify::new(),
        beacon: Mutex::new(None),
    });
    let handle = app.handle().clone();
    build_tray(&handle)?;
    offer(&handle, files(args, &std::env::current_dir().unwrap_or_default()));
    tauri::async_runtime::spawn(start_server(handle.clone()));
    tauri::async_runtime::spawn(pass_news_on(handle.clone()));
    keep_watch(handle.clone());
    let to = handle.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(batch) = arrivals.recv().await {
            arrived(&to, &batch);
        }
    });

    if !hidden {
        open(&handle);
    }
    Ok(())
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some(firewall::ALLOW) {
        std::process::exit(firewall::allow_here());
    }

    let app = tauri::Builder::default()
        // first, so a second start only passes its files on
        .plugin(tauri_plugin_single_instance::init(|app, args, folder| {
            if args.iter().any(|a| a == LEAVE) {
                return app.exit(0);
            }
            offer(app, files(args.into_iter().skip(1), Path::new(&folder)));
            show(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::boot,
            commands::painted,
            commands::pick_files,
            commands::paste,
            commands::open_item,
            commands::reveal_item,
            commands::dismiss,
            commands::clear,
            commands::open_inbox,
            commands::pick_folder,
            commands::save_settings,
            commands::new_code,
            commands::use_address,
            commands::firewall,
            commands::allow_phones,
            commands::open_licenses,
            commands::visit,
            commands::quit,
        ])
        .setup(setup)
        .on_window_event(|window, event| {
            let app = window.app_handle();
            let Some(core) = app.try_state::<Core>() else { return };
            match event {
                WindowEvent::Resized(_) => core.lower(app, window.is_minimized().unwrap_or_default()),
                WindowEvent::Focused(true) => core.lower(app, false),
                WindowEvent::CloseRequested { api, .. } => {
                    if core.settings().background {
                        api.prevent_close();
                        hide(app);
                    } else {
                        app.exit(0);
                    }
                }
                WindowEvent::DragDrop(event) => {
                    let over = match event {
                        DragDropEvent::Enter { paths, .. } => !paths.is_empty(),
                        DragDropEvent::Over { .. } => return,
                        DragDropEvent::Drop { paths, .. } => {
                            offer(app, paths.clone());
                            false
                        }
                        _ => false,
                    };
                    let _ = app.emit("drag", over);
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("the window system did not start");

    app.run(|app, event| match event {
        // it goes on without the window
        RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        RunEvent::Exit => {
            let core = app.state::<Core>();
            drop(core.beacon.lock().unwrap().take());
            tauri::async_runtime::block_on(core.hub.close());
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_files_are_taken_from_the_arguments() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("Фото 1.jpg"), "x").unwrap();
        let args = ["--hidden", "Фото 1.jpg", "missing.txt"].map(String::from);
        assert_eq!(files(args, dir.path()), [dir.path().join("Фото 1.jpg")]);
    }

    #[test]
    fn notices_read_naturally() {
        let names = |n: usize| (1..=n).map(|i| format!("{i}.jpg")).collect::<Vec<_>>();
        assert_eq!(announcement(&names(1), Language::Uk), ("Файл отримано".into(), "1.jpg".into()));
        assert_eq!(announcement(&names(3), Language::Uk), ("Отримано 3 файли".into(), "1.jpg, 2.jpg, 3.jpg".into()));
        for (n, title) in [(5, "Отримано 5 файлів"), (12, "Отримано 12 файлів"), (21, "Отримано 21 файл"), (22, "Отримано 22 файли")] {
            assert_eq!(announcement(&names(n), Language::Uk).0, title);
        }
        for (n, title) in [(2, "2 fișiere primite"), (19, "19 fișiere primite"), (20, "20 de fișiere primite"), (101, "101 fișiere primite")] {
            assert_eq!(announcement(&names(n), Language::Ro).0, title);
        }
        assert_eq!(announcement(&names(2), Language::He).0, "התקבלו 2 קבצים");
        assert_eq!(announcement(&names(4), Language::En), ("4 files received".into(), "1.jpg, 2.jpg, 3.jpg…".into()));
    }
}
