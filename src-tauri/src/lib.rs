mod categories;
mod organizer;

use organizer::{RunRecord, ScanResult, Settings};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex};
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as _};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

const CHANGED: &str = "rattib://changed";
const HISTORY_LIMIT: usize = 50;

struct AppState {
    settings: Mutex<Settings>,
    history: Mutex<Vec<RunRecord>>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    /// Serializes organize/undo so the watcher and the UI never move files at the same time.
    op: Mutex<()>,
    tray: Mutex<Option<TrayIcon>>,
    data_dir: PathBuf,
}

impl AppState {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
    fn save_settings(&self) {
        save_json(&self.data_dir.join("settings.json"), &*self.settings.lock().unwrap());
    }
    fn save_history(&self) {
        save_json(&self.data_dir.join("history.json"), &*self.history.lock().unwrap());
    }
}

fn load_json<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

fn save_json<T: Serialize>(path: &Path, value: &T) {
    if let Ok(bytes) = serde_json::to_vec_pretty(value) {
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, bytes).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn tr(lang: &str, key: &str) -> &'static str {
    let ar = lang != "en";
    match key {
        "organize" => if ar { "رتّب دلوقتي" } else { "Organize now" },
        "auto" => if ar { "تنظيم تلقائي" } else { "Auto-organize" },
        "open" => if ar { "افتح رتّب" } else { "Open Rattib" },
        "open_root" => if ar { "افتح المجلد" } else { "Open folder" },
        "quit" => if ar { "إنهاء" } else { "Quit" },
        _ => "",
    }
}

// MARK: Views sent to the UI

#[derive(Serialize)]
struct RunView {
    id: u64,
    count: usize,
    folders: usize,
    first_name: String,
    first_category: String,
    failures: Vec<String>,
    automatic: bool,
    undone: bool,
}

impl From<&RunRecord> for RunView {
    fn from(r: &RunRecord) -> Self {
        let folders: HashSet<&str> = r.moves.iter().map(|m| m.category.as_str()).collect();
        let first = r.moves.first();
        RunView {
            id: r.id,
            count: r.moves.len(),
            folders: folders.len(),
            first_name: first.and_then(|m| m.to.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            first_category: first.map(|m| m.category.clone()).unwrap_or_default(),
            failures: r.failures.iter().take(20).cloned().collect(),
            automatic: r.automatic,
            undone: r.undone,
        }
    }
}

#[derive(Serialize)]
struct OrganizeOutcome {
    moved: usize,
    failures: Vec<String>,
}

// MARK: Core actions (shared by commands, tray and watcher)

fn run_organize(app: &AppHandle, exclude: HashSet<String>, automatic: bool) -> (OrganizeOutcome, usize) {
    let state = app.state::<AppState>();
    let _guard = state.op.lock().unwrap();
    let settings = state.settings();
    let settle = Duration::from_secs(if automatic { 5 } else { 3 });
    let (record, skipped) = organizer::organize(&settings, settle, &exclude, automatic);
    let outcome = OrganizeOutcome { moved: record.moves.len(), failures: record.failures.clone() };

    if !record.moves.is_empty() || !record.failures.is_empty() {
        let mut history = state.history.lock().unwrap();
        history.push(record);
        let excess = history.len().saturating_sub(HISTORY_LIMIT);
        history.drain(..excess);
        drop(history);
        state.save_history();
        let _ = app.emit(CHANGED, ());
    }

    if automatic && outcome.moved > 0 && settings.notify {
        let body = if settings.language == "en" {
            format!("Moved {} item(s) into their folders", outcome.moved)
        } else {
            format!("تم نقل {} عنصر إلى مجلداتها", outcome.moved)
        };
        let _ = app.notification().builder().title("Rattib — رتّب").body(body).show();
    }
    (outcome, skipped)
}

fn run_undo_last(app: &AppHandle) -> usize {
    let state = app.state::<AppState>();
    let _guard = state.op.lock().unwrap();
    let record = {
        let history = state.history.lock().unwrap();
        history.iter().rev().find(|r| !r.undone && !r.moves.is_empty()).cloned()
    };
    let Some(record) = record else { return 0 };
    let restored = organizer::undo(&record);
    if let Some(r) = state.history.lock().unwrap().iter_mut().find(|r| r.id == record.id) {
        r.undone = true;
    }
    state.save_history();
    let _ = app.emit(CHANGED, ());
    restored
}

/// Watches the top level of the root and organizes new arrivals once they have settled.
fn restart_watcher(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut slot = state.watcher.lock().unwrap();
    *slot = None; // dropping the old watcher disconnects its worker thread
    let settings = state.settings();
    if !settings.auto_mode {
        return;
    }

    let (tx, rx) = mpsc::channel::<()>();
    let _ = tx.send(()); // tidy up whatever is already waiting
    let Ok(mut watcher) = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if res.is_ok() {
            let _ = tx.send(());
        }
    }) else {
        return;
    };
    use notify::Watcher;
    if watcher.watch(&settings.root, notify::RecursiveMode::NonRecursive).is_err() {
        return;
    }
    *slot = Some(watcher);

    let app = app.clone();
    std::thread::spawn(move || {
        let mut again = false;
        loop {
            if !again && rx.recv().is_err() {
                return;
            }
            // Debounce: wait for two quiet seconds.
            loop {
                match rx.recv_timeout(Duration::from_secs(2)) {
                    Ok(()) => continue,
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            let (_, skipped) = run_organize(&app, HashSet::new(), true);
            // Something was still downloading: look again once it has had time to finish.
            again = skipped > 0;
            if again {
                if let Err(mpsc::RecvTimeoutError::Disconnected) = rx.recv_timeout(Duration::from_secs(6)) {
                    return;
                }
            }
        }
    });
}

fn build_tray_menu(app: &AppHandle, settings: &Settings) -> tauri::Result<Menu<tauri::Wry>> {
    let lang = settings.language.as_str();
    Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "organize", tr(lang, "organize"), true, None::<&str>)?,
            &CheckMenuItem::with_id(app, "auto", tr(lang, "auto"), true, settings.auto_mode, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "open", tr(lang, "open"), true, None::<&str>)?,
            &MenuItem::with_id(app, "open_root", tr(lang, "open_root"), true, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, "quit", tr(lang, "quit"), true, None::<&str>)?,
        ],
    )
}

fn refresh_tray(app: &AppHandle) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let tray = state.tray.lock().unwrap().clone();
    if let (Some(tray), Ok(menu)) = (tray, build_tray_menu(app, &settings)) {
        let _ = tray.set_menu(Some(menu));
    }
}

fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn apply_settings(app: &AppHandle, settings: Settings) {
    let state = app.state::<AppState>();
    let root_or_auto_changed = {
        let mut current = state.settings.lock().unwrap();
        let changed = current.root != settings.root || current.auto_mode != settings.auto_mode;
        *current = settings;
        changed
    };
    state.save_settings();
    if root_or_auto_changed {
        restart_watcher(app);
    }
    refresh_tray(app);
    let _ = app.emit(CHANGED, ());
}

// MARK: Commands

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn update_settings(app: AppHandle, settings: Settings) {
    apply_settings(&app, settings);
}

#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    let current = app.state::<AppState>().settings();
    let picked = app.dialog().file().set_directory(&current.root).blocking_pick_folder()?;
    let path = picked.into_path().ok()?;
    apply_settings(&app, Settings { root: path.clone(), ..current });
    Some(path.to_string_lossy().to_string())
}

#[tauri::command]
async fn scan(app: AppHandle) -> Result<ScanResult, String> {
    let settings = app.state::<AppState>().settings();
    tauri::async_runtime::spawn_blocking(move || organizer::scan(&settings)).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn organize(app: AppHandle, exclude: Vec<String>) -> Result<OrganizeOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || run_organize(&app, exclude.into_iter().collect(), false).0)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn undo_last(app: AppHandle) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || run_undo_last(&app)).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn history(state: State<AppState>) -> Vec<RunView> {
    state.history.lock().unwrap().iter().rev().map(RunView::from).collect()
}

#[tauri::command]
fn open_category(app: AppHandle, id: Option<String>) -> Result<(), String> {
    let root = app.state::<AppState>().settings().root;
    let path = id.map(|id| root.join(id)).filter(|p| p.exists()).unwrap_or(root);
    app.opener().open_path(path.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let launcher = app.autolaunch();
    let result = if enabled { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| e.to_string())?;
    Ok(launcher.is_enabled().unwrap_or(false))
}

#[tauri::command]
async fn confirm(app: AppHandle, message: String, ok: String, cancel: String) -> bool {
    app.dialog().message(message).buttons(MessageDialogButtons::OkCancelCustom(ok, cancel)).blocking_show()
}

#[tauri::command]
fn categories_list() -> Vec<(String, String)> {
    categories::CATEGORIES.iter().map(|c| (c.id.to_string(), c.label.to_string())).collect()
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let settings: Settings = load_json(&data_dir.join("settings.json")).unwrap_or_default();
            let history: Vec<RunRecord> = load_json(&data_dir.join("history.json")).unwrap_or_default();
            let tray_menu = build_tray_menu(app.handle(), &settings)?;
            app.manage(AppState {
                settings: Mutex::new(settings),
                history: Mutex::new(history),
                watcher: Mutex::new(None),
                op: Mutex::new(()),
                tray: Mutex::new(None),
                data_dir,
            });

            // macOS tints a black template icon for the menu bar; Windows shows the full-colour app icon in the tray.
            let tray = TrayIconBuilder::with_id("rattib");
            let tray = if cfg!(target_os = "macos") {
                tray.icon_templated(tauri::include_image!("icons/tray.png"))
            } else {
                tray.icon(app.default_window_icon().cloned().expect("bundle icon").to_owned())
            };
            let tray = tray
                .tooltip("Rattib — رتّب")
                .menu(&tray_menu)
                .show_menu_on_left_click(cfg!(target_os = "macos"))
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "organize" => {
                        let app = app.clone();
                        std::thread::spawn(move || run_organize(&app, HashSet::new(), false));
                    }
                    "auto" => {
                        let state = app.state::<AppState>();
                        let mut s = state.settings();
                        s.auto_mode = !s.auto_mode;
                        apply_settings(app, s);
                    }
                    "open" => show_main(app),
                    "open_root" => {
                        let _ = open_category(app.clone(), None);
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                        if !cfg!(target_os = "macos") {
                            show_main(tray.app_handle());
                        }
                    }
                })
                .build(app)?;
            *app.state::<AppState>().tray.lock().unwrap() = Some(tray);

            if !std::env::args().any(|a| a == "--hidden") {
                show_main(app.handle());
            }
            restart_watcher(app.handle());
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps Rattib in the tray / menu bar so auto-organize keeps running.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            update_settings,
            pick_folder,
            scan,
            organize,
            undo_last,
            history,
            open_category,
            get_autostart,
            set_autostart,
            confirm,
            categories_list,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Rattib")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { .. } = _event {
                show_main(_app);
            }
        });
}
