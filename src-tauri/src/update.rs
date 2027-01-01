//! Keeps the app itself up to date. New versions come from this project's GitHub releases and are
//! installed only if they carry the project's signature. An open window is never interrupted.
use crate::{lock, model::Phase, open_window, own_dir, push, App};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc}, time::Duration};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

/// A downloaded and verified version, waiting for a good moment.
pub struct Ready { pub update: Update, bytes: Vec<u8> }

/// What the app does once the new version is in place.
#[derive(Clone, Copy, PartialEq)]
pub enum After { Tray, Window, Nothing }

/// Passed by the installer when it starts the app again.
const UPDATED: &str = "--updated";

/// Left behind when the window should come back after an update.
fn reopen_mark(app: &AppHandle) -> Option<PathBuf> {
    Some(own_dir().or_else(|| Some(app.path().config_dir().ok()?.join("rehang")))?.join("reopen"))
}

/// Whether this start should show the window: always, unless Windows or an update started the app quietly.
pub fn starts_open(app: &AppHandle) -> bool {
    let reopen = reopen_mark(app).is_some_and(|m| std::fs::remove_file(m).is_ok());
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    if has(UPDATED) { reopen } else { !has("--hidden") }
}

/// Looks for a newer version, downloads it, and installs it straight away if no window is open.
pub async fn look(app: &AppHandle) {
    static BUSY: AtomicBool = AtomicBool::new(false);
    if cfg!(debug_assertions) || std::env::var_os("REHANG_OFFLINE").is_some() { return }
    if BUSY.swap(true, Ordering::SeqCst) { return }
    if let Err(e) = fetch(app).await { eprintln!("Could not update: {e}") }
    BUSY.store(false, Ordering::SeqCst);
    if app.get_webview_window("main").is_none() { let _ = install(app, After::Tray); }
}

async fn fetch(app: &AppHandle) -> tauri_plugin_updater::Result<()> {
    let s = app.state::<Arc<App>>().inner().clone();
    let updater = app.updater_builder().timeout(Duration::from_secs(30)).installer_arg(UPDATED).build()?;
    let Some(mut update) = updater.check().await? else { return Ok(()) };
    if lock(&s.ready).as_ref().is_some_and(|r| r.update.version == update.version) { return Ok(()) }
    update.timeout = Some(Duration::from_secs(1800));
    let bytes = update.download(|_, _| {}, || {}).await?;
    *lock(&s.ready) = Some(Ready { update, bytes });
    push(app);
    Ok(())
}

/// Each update leaves its installer in the temp folder. Removes the ones from earlier updates.
fn clear_old_installers(name: &str) {
    for f in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let folder = f.file_name().to_string_lossy().into_owned();
        if folder.starts_with(&format!("{name}-")) && folder.contains("-updater-") { let _ = std::fs::remove_dir_all(f.path()); }
    }
}

/// Hands over to the installer, which ends this process. Returns only if nothing was installed.
pub fn install(app: &AppHandle, after: After) -> Result<(), String> {
    let s = app.state::<Arc<App>>().inner().clone();
    if after != After::Nothing && s.sync.state().phase != Phase::Idle {
        return Err("Pictures are still downloading. Try again when they are done.".into());
    }
    let Some(Ready { update, bytes }) = lock(&s.ready).take() else { return Ok(()) };
    let mark = reopen_mark(app);
    if let (After::Window, Some(m)) = (after, &mark) { let _ = std::fs::write(m, ""); }
    clear_old_installers(&app.package_info().name);
    let update = update.restart_after_install(after != After::Nothing);
    let failed = update.install(&bytes).err();
    if let Some(m) = mark { let _ = std::fs::remove_file(m); }
    push(app);
    failed.map_or(Ok(()), |e| { eprintln!("Could not update: {e}"); Err("The update could not be installed. Rehang will try again later.".into()) })
}

/// The window has just closed while the app stays in the tray: a good moment to update.
pub fn window_closed(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        // Opened again meanwhile: leave it alone.
        if app.get_webview_window("main").is_none() { let _ = install(&app, After::Tray); }
    });
}

/// Shows the window on a normal start.
pub fn open_if_wanted(app: &AppHandle) { if starts_open(app) { open_window(app) } }
