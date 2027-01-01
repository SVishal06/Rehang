//! Rehang: the window, the tray and the commands the interface can call.
mod desktop;
pub mod github;
pub mod library;
pub mod model;
pub mod picture;
pub mod sync;
mod update;

use desktop::Snapshot;
use library::{Library, Meta};
use model::*;
use std::{
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex},
    time::Duration,
};
use sync::{lock, Shared, Sync};
use tauri::{
    http, menu::{MenuBuilder, MenuItemBuilder}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    utils::config::Color, webview::PageLoadEvent, AppHandle, Emitter, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;

struct App {
    lib: Shared,
    sync: Sync,
    undo: Mutex<Option<(Snapshot, Option<String>)>>,
    /// Wakes the timer when the checking interval changes.
    interval_changed: tokio::sync::Notify,
    /// Set when a notification was clicked before the window existed.
    open_arrivals: AtomicBool,
    /// A newer version of the app, downloaded and waiting.
    ready: Mutex<Option<update::Ready>>,
}
type Ctx<'a> = tauri::State<'a, Arc<App>>;

/// Lets automated checks run against a throwaway library.
fn test_dir() -> Option<PathBuf> { std::env::var_os("REHANG_DATA").map(PathBuf::from) }

/// A folder named `data` beside the program, if there is one, holds everything the app saves.
/// That keeps it all on one drive. Without it, the usual Windows folders are used.
fn own_dir() -> Option<PathBuf> {
    test_dir().or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("data")).filter(|d| d.is_dir()))
}

fn view(app: &AppHandle, s: &App) -> State {
    let size = app.primary_monitor().ok().flatten().map(|m| *m.size());
    let lib = lock(&s.lib);
    State {
        items: lib.db.items.clone(),
        current_id: lib.db.current_id.clone(),
        can_undo: lock(&s.undo).is_some(),
        settings: lib.db.settings.clone(),
        sources: lib.db.sources.iter().map(|x| Source { seen: None, etag: None, ..x.clone() }).collect(),
        sync: s.sync.state(),
        version: app.package_info().version.to_string(),
        update: lock(&s.ready).as_ref().map(|r| r.update.version.clone()),
        screen: size.map_or(ScreenSize { width: 1920, height: 1080 }, |m| ScreenSize { width: m.width, height: m.height }),
    }
}

/// Sends the new state to the window, at most every 60 ms.
fn push(app: &AppHandle) {
    static PENDING: AtomicBool = AtomicBool::new(false);
    if PENDING.swap(true, Ordering::SeqCst) { return }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(60)).await;
        PENDING.store(false, Ordering::SeqCst);
        if app.get_webview_window("main").is_some() {
            let s = app.state::<Arc<App>>();
            let _ = app.emit("state", view(&app, &s));
        }
    });
}

fn commit(app: &AppHandle, s: &App) -> Outcome {
    let saved = lock(&s.lib).save();
    push(app);
    saved.into()
}
fn fail(msg: &str) -> Outcome { Err(msg.to_string()).into() }

/// The window is created on demand and fully released when closed, so the tray app stays small.
fn open_window(app: &AppHandle) {
    let app = app.clone();
    // Building a window from an event handler can deadlock on Windows, hence the task.
    tauri::async_runtime::spawn(async move {
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let mut b = WebviewWindowBuilder::new(&app, "main", WebviewUrl::default())
            .title("Rehang")
            .inner_size(1360.0, 860.0)
            .min_inner_size(880.0, 600.0)
            .center()
            .decorations(false)
            .visible(false)
            .background_color(Color(27, 28, 29, 255))
            .on_navigation(|url| matches!(url.host_str(), Some("tauri.localhost" | "localhost")))
            .on_page_load(|w, e| {
                if e.event() == PageLoadEvent::Finished {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            });
        if let Some(dir) = own_dir() { b = b.data_directory(dir.join("webview")) }
        if let Err(e) = b.build() { eprintln!("Could not open the window: {e}") }
    });
}

fn notify(app: &AppHandle, count: usize) {
    use tauri_winrt_notification::Toast;
    let id = if cfg!(debug_assertions) { Toast::POWERSHELL_APP_ID } else { app.config().identifier.as_str() };
    let title = if count == 1 { "1 new wallpaper".to_string() } else { format!("{count} new wallpapers") };
    let handle = app.clone();
    let _ = Toast::new(id).title(&title).text1("Have a look and keep the ones you like.")
        .on_activated(move |_| {
            handle.state::<Arc<App>>().open_arrivals.store(true, Ordering::SeqCst);
            open_window(&handle);
            let _ = handle.emit("open", "arrivals");
            Ok(())
        })
        .show();
}

async fn check(app: &AppHandle) {
    let s = app.state::<Arc<App>>().inner().clone();
    let added = s.sync.run().await;
    let watching = app.get_webview_window("main").is_some_and(|w| w.is_focused().unwrap_or(false));
    if added > 0 && !watching { notify(app, added) }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { update::look(&app).await });
}

#[tauri::command]
fn get_state(app: AppHandle, s: Ctx) -> State { view(&app, &s) }

/// True once after a notification was clicked, so a freshly opened window knows where to go.
#[tauri::command]
fn take_open_request(s: Ctx) -> bool { s.open_arrivals.swap(false, Ordering::SeqCst) }

#[tauri::command(async)]
fn apply(app: AppHandle, s: Ctx, id: String, fit: Fit) -> Outcome {
    let (path, root, before) = {
        let lib = lock(&s.lib);
        let Some(item) = lib.get(&id) else { return fail("That wallpaper is no longer in the library.") };
        (lib.path_of(item), lib.root.clone(), lib.db.current_id.clone())
    };
    let result = Snapshot::take(&root).and_then(|snap| desktop::set(&path, fit).map(|()| snap));
    match result {
        Err(e) => Err(e).into(),
        Ok(snap) => {
            *lock(&s.undo) = Some((snap, before));
            {
                let mut lib = lock(&s.lib);
                lib.db.current_id = Some(id);
                lib.db.settings.fit = fit;
            }
            commit(&app, &s)
        }
    }
}

#[tauri::command(async)]
fn undo(app: AppHandle, s: Ctx) -> Outcome {
    let Some((snap, id)) = lock(&s.undo).take() else { return fail("There is nothing to undo.") };
    if let Err(e) = snap.restore() { return Err(e).into() }
    lock(&s.lib).db.current_id = id;
    commit(&app, &s)
}

#[tauri::command(async)]
fn keep(app: AppHandle, s: Ctx, id: String, collection: Collection) -> Outcome {
    lock(&s.lib).keep(&id, collection);
    commit(&app, &s)
}
#[tauri::command(async)]
fn remove(app: AppHandle, s: Ctx, id: String) -> Outcome {
    lock(&s.lib).remove(&id);
    commit(&app, &s)
}
#[tauri::command(async)]
fn restore(app: AppHandle, s: Ctx, id: String) -> Outcome {
    if !lock(&s.lib).restore(&id) { return fail("That picture has already been deleted.") }
    commit(&app, &s)
}

#[tauri::command]
async fn check_now(app: AppHandle, s: Ctx<'_>) -> Result<Outcome, ()> {
    check(&app).await;
    Ok(s.sync.state().error.map_or(Ok(()), Err).into())
}

/// Installs the waiting version and opens the window again.
#[tauri::command(async)]
fn install_update(app: AppHandle) -> Outcome { update::install(&app, update::After::Window).into() }

#[tauri::command(async)]
fn set_settings(app: AppHandle, s: Ctx, patch: SettingsPatch) -> Outcome {
    if let Some(on) = patch.start_with_windows {
        if !cfg!(debug_assertions) && test_dir().is_none() {
            let auto = app.autolaunch();
            let done = if on { auto.enable() } else if auto.is_enabled().unwrap_or(false) { auto.disable() } else { Ok(()) };
            if done.is_err() { return fail("Windows didn't allow changing the startup setting.") }
        }
    }
    {
        let set = &mut lock(&s.lib).db.settings;
        if let Some(h) = patch.interval_hours.filter(|h| [1, 6, 24, 168].contains(h)) { set.interval_hours = h }
        if let Some(v) = patch.run_in_tray { set.run_in_tray = v }
        if let Some(v) = patch.start_with_windows { set.start_with_windows = v }
    }
    s.interval_changed.notify_one();
    commit(&app, &s)
}

#[tauri::command]
async fn add_source(app: AppHandle, s: Ctx<'_>, input: String) -> Result<Outcome, ()> {
    let Some((repo, prefix)) = github::parse_repo(&input) else {
        return Ok(fail("Use a GitHub address like github.com/owner/repo."));
    };
    let src = Source { repo, prefix, enabled: true, ..Default::default() };
    let listed = |s: &App| lock(&s.lib).db.sources.iter().any(|x| x.repo.eq_ignore_ascii_case(&src.repo));
    let known = format!("{} is already on the list.", src.repo);
    if listed(&s) { return Ok(fail(&known)) }
    match github::fetch_tree(s.sync.http(), &src).await {
        Err(e) => return Ok(fail(&e)),
        Ok(github::Tree::Files { files, .. }) if files.is_empty() => {
            return Ok(fail(&format!("{} has no JPG, PNG or WebP pictures.", src.repo)));
        }
        Ok(_) => {}
    }
    if listed(&s) { return Ok(fail(&known)) }
    lock(&s.lib).db.sources.push(src);
    let out = commit(&app, &s);
    tauri::async_runtime::spawn(async move { check(&app).await });
    Ok(out)
}
#[tauri::command(async)]
fn set_source_enabled(app: AppHandle, s: Ctx, repo: String, enabled: bool) -> Outcome {
    if let Some(x) = lock(&s.lib).db.sources.iter_mut().find(|x| x.repo == repo) {
        x.enabled = enabled;
        x.last_error = None;
    }
    commit(&app, &s)
}
#[tauri::command(async)]
fn remove_source(app: AppHandle, s: Ctx, repo: String) -> Outcome {
    lock(&s.lib).db.sources.retain(|x| x.repo != repo || x.builtin);
    commit(&app, &s)
}
#[tauri::command(async)]
fn open_source(s: Ctx, id: String, original: bool) {
    const TRUSTED: [&str; 3] = ["https://github.com/", "https://unsplash.com/", "https://www.pexels.com/"];
    let url = lock(&s.lib).get(&id).map(|i| if original { i.original_url.clone() } else { i.source_url.clone() });
    if let Some(u) = url.filter(|u| TRUSTED.iter().any(|t| u.starts_with(t))) {
        let _ = tauri_plugin_opener::open_url(u, None::<&str>);
    }
}
/// Opens a collection's page. Only repos that are already part of the library can be opened.
#[tauri::command(async)]
fn open_repo(s: Ctx, repo: String) {
    if lock(&s.lib).db.items.iter().any(|i| i.repo == repo) {
        let _ = tauri_plugin_opener::open_url(format!("https://github.com/{repo}"), None::<&str>);
    }
}
#[tauri::command(async)]
fn set_fullscreen(app: AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_fullscreen().unwrap_or(false) != on && w.set_fullscreen(on).is_ok() { let _ = app.emit("fullscreen", on); }
    }
}

/// Serves pictures to the window: /thumb/<id> or /full/<id>. Only ids in the library resolve to a file.
fn serve(s: &App, path: &str) -> http::Response<Vec<u8>> {
    let found = path.trim_start_matches('/').split_once('/').and_then(|(kind, id)| {
        let (image, thumb) = { let lib = lock(&s.lib); (lib.path_of(lib.get(id)?), lib.thumb(id)) };
        match kind {
            "thumb" => Some((library::read_thumb(&image, &thumb)?, false)),
            "full" => Some((std::fs::read(&image).ok()?, image.extension()? == "png")),
            _ => None,
        }
    });
    match found {
        Some((bytes, png)) => http::Response::builder()
            .header("Content-Type", if png { "image/png" } else { "image/jpeg" })
            .header("Cache-Control", "max-age=31536000, immutable").body(bytes),
        None => http::Response::builder().status(404).body(Vec::new()),
    }.expect("the response is built from fixed, valid parts")
}

/// Adds the pictures packed into a personal build. Other builds have none, and download what they can instead.
/// Decoding runs several at a time.
async fn seed(app: &AppHandle, s: &App, catalog: &[CatalogEntry]) {
    use futures::StreamExt;
    let Ok(root) = app.path().resource_dir() else { return };
    let owned = lock(&s.lib).owned();
    let missing: Vec<CatalogEntry> = catalog.iter()
        .filter(|c| !owned.contains(&c.id) && c.seed.as_ref().is_some_and(|f| root.join("seed").join(f).is_file())).cloned().collect();
    let mut jobs = futures::stream::iter(missing).map(|c| {
        let file = root.join("seed").join(c.seed.as_deref().unwrap_or_default());
        async move {
            let ready = tokio::task::spawn_blocking(move || picture::prepare(std::fs::read(file).ok()?, None, false)).await;
            (c, ready.ok().flatten())
        }
    }).buffered(4);
    while let Some((c, ready)) = jobs.next().await {
        let Some(ready) = ready else { eprintln!("Could not read {:?}", c.seed); continue };
        let _ = lock(&s.lib).add(ready, Meta::from(&c));
        push(app);
    }
    let _ = lock(&s.lib).save();
}

/// Everything that happens in the background, for as long as the app runs.
async fn background(app: AppHandle, catalog: Vec<CatalogEntry>) {
    let s = app.state::<Arc<App>>().inner().clone();
    seed(&app, &s, &catalog).await;
    if std::env::var_os("REHANG_OFFLINE").is_some() { return }
    loop {
        check(&app).await;
        loop {
            let hours = lock(&s.lib).db.settings.interval_hours.max(1);
            tokio::select! {
                () = tokio::time::sleep(Duration::from_secs(hours * 3600)) => break,
                () = s.interval_changed.notified() => {}
            }
        }
    }
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let base = match own_dir() { Some(d) => d, None => app.path().config_dir()?.join("rehang") };
    let mut lib = Library::open(base.join("library"))?;
    // If the wallpaper was changed outside the app, don't claim ours is still up.
    let up = lib.db.current_id.as_deref().and_then(|id| lib.get(id)).map(|i| lib.path_of(i));
    if !up.is_some_and(|p| p.to_string_lossy().eq_ignore_ascii_case(&desktop::current())) { lib.db.current_id = None }

    let catalog: Vec<CatalogEntry> = serde_json::from_str(include_str!("catalog.json"))?;
    lib.refresh_credits(&catalog);
    let lib = Arc::new(Mutex::new(lib));
    let handle = app.handle().clone();
    let sync = Sync::new(lib.clone(), Box::<github::Web>::default(), catalog.clone(), move || push(&handle));
    app.manage(Arc::new(App { lib, sync, undo: Mutex::new(None), interval_changed: Default::default(), open_arrivals: AtomicBool::new(false), ready: Mutex::new(None) }));

    let menu = MenuBuilder::new(app)
        .item(&MenuItemBuilder::with_id("open", "Open Rehang").build(app)?)
        .item(&MenuItemBuilder::with_id("check", "Check for new wallpapers").build(app)?)
        .separator()
        .item(&MenuItemBuilder::with_id("quit", "Quit").build(app)?)
        .build()?;
    TrayIconBuilder::new()
        .icon(app.default_window_icon().cloned().ok_or("the app icon is missing")?)
        .tooltip("Rehang")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => open_window(app),
            "check" => { let app = app.clone(); tauri::async_runtime::spawn(async move { check(&app).await }); }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { open_window(tray.app_handle()) }
        })
        .build(app)?;

    update::open_if_wanted(app.handle());
    tauri::async_runtime::spawn(background(app.handle().clone(), catalog));
    Ok(())
}

pub fn run() {
    let mut b = tauri::Builder::default();
    if test_dir().is_none() { b = b.plugin(tauri_plugin_single_instance::init(|app, _, _| open_window(app))) }
    b.plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .register_asynchronous_uri_scheme_protocol("wall", |ctx, req, reply| {
            let s = ctx.app_handle().state::<Arc<App>>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || reply.respond(serve(&s, req.uri().path())));
        })
        .invoke_handler(tauri::generate_handler![
            get_state, take_open_request, apply, undo, keep, remove, restore, check_now, set_settings,
            add_source, set_source_enabled, remove_source, open_source, open_repo, set_fullscreen, install_update
        ])
        .setup(setup)
        .build(tauri::generate_context!())
        .expect("Rehang could not start")
        .run(|app, e| {
            // Closing the window leaves the tray running, unless that is switched off.
            // Either way, a waiting update goes in now that nobody is looking.
            if let RunEvent::ExitRequested { code, api, .. } = e {
                if code.is_none() && lock(&app.state::<Arc<App>>().lib).db.settings.run_in_tray {
                    api.prevent_exit();
                    update::window_closed(app);
                } else {
                    let _ = update::install(app, update::After::Nothing);
                }
            }
        });
}
