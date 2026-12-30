#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use selenium::{engine::{self, Edit, Gray, Guides, Rgba}, files::{self, Done, Folder, Photo}, photo::{self, R}};
use serde::Serialize;
use std::{collections::VecDeque, fs, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst}, Mutex}};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, State, WebviewWindow};

const PREVIEW: u32 = 1800;
struct Open { path: PathBuf, clean: Rgba, fixed: Rgba, guides: Guides, mask: Option<Gray>, rim: Gray, seen: Option<Rgba> }
#[derive(Default)]
struct App { open: Mutex<Option<Open>>, dirty: AtomicBool, stop: AtomicBool, cache: Mutex<VecDeque<(String, Vec<u8>, &'static str)>> }

/* ---------- choosing files ---------- */
fn test_pick() -> Option<Vec<PathBuf>> { let f = std::env::var_os("SELENIUM_TEST_PICK")?; Some(fs::read_to_string(f).ok()?.lines().map(PathBuf::from).collect()) }
#[cfg(windows)]
fn dialog(w: &WebviewWindow, title: &str) -> rfd::FileDialog { rfd::FileDialog::new().set_parent(w).set_title(title) }
#[cfg(not(windows))]
fn dialog(w: &WebviewWindow, title: &str) -> Ask { Ask(rfd::AsyncFileDialog::new().set_parent(w).set_title(title)) }
/// macOS only lets other threads open a dialog this way.
#[cfg(not(windows))]
struct Ask(rfd::AsyncFileDialog);
#[cfg(not(windows))]
impl Ask {
    fn add_filter(self, name: &str, ext: &[&str]) -> Self { let both: Vec<String> = ext.iter().flat_map(|e| [e.to_string(), e.to_uppercase()]).collect(); Ask(self.0.add_filter(name, &both)) } // Linux cares about capitals
    fn set_directory(self, d: &Path) -> Self { Ask(self.0.set_directory(d)) }
    fn set_file_name(self, n: String) -> Self { Ask(self.0.set_file_name(n)) }
    fn pick_folder(self) -> Option<PathBuf> { pollster::block_on(self.0.pick_folder()).map(|f| f.path().into()) }
    fn pick_file(self) -> Option<PathBuf> { pollster::block_on(self.0.pick_file()).map(|f| f.path().into()) }
    fn pick_files(self) -> Option<Vec<PathBuf>> { pollster::block_on(self.0.pick_files()).map(|l| l.iter().map(|f| f.path().into()).collect()) }
    fn save_file(self) -> Option<PathBuf> { pollster::block_on(self.0.save_file()).map(|f| f.path().into()) }
}
fn folder(w: &WebviewWindow, title: &str) -> Option<PathBuf> { match test_pick() { Some(v) => v.into_iter().next(), None => dialog(w, title).pick_folder() } }

#[tauri::command(async)]
fn pick_folder(window: WebviewWindow) -> R<Option<Folder>> { folder(&window, "Choose a folder of photos").map(|d| files::scan(&d)).transpose() }
#[tauri::command(async)]
fn scan(dir: PathBuf) -> R<Folder> { files::scan(&dir) }
#[tauri::command(async)]
fn pick_photos(window: WebviewWindow, many: bool) -> R<Vec<Photo>> {
    let list = match test_pick() { Some(v) => v, None => { let d = dialog(&window, if many { "Choose the photos to change" } else { "Choose a photo to edit" }).add_filter("Photos", &photo::NATIVE); if many { d.pick_files().unwrap_or_default() } else { d.pick_file().into_iter().collect() } } };
    list.iter().map(|p| files::describe(p)).collect()
}
#[derive(Serialize, Default)]
struct Dropped { folder: Option<Folder>, photo: Option<Photo> }
#[tauri::command(async)]
fn dropped(path: PathBuf) -> R<Dropped> {
    if path.is_dir() { return Ok(Dropped { folder: Some(files::scan(&path)?), photo: None }); }
    Ok(Dropped { folder: None, photo: photo::is_photo(&path).then(|| files::describe(&path)).transpose()? })
}
#[tauri::command(async)]
fn pick_destination(window: WebviewWindow) -> Option<PathBuf> { folder(&window, "Move the separation stack to…") }

/* ---------- sorting: where photos go ---------- */
fn pictures(app: &AppHandle) -> R<PathBuf> { if let Some(p) = std::env::var_os("SELENIUM_TEST_PICTURES") { return Ok(p.into()); } app.path().picture_dir().or_else(|_| app.path().home_dir().map(|h| h.join("Pictures"))).map_err(|e| e.to_string()) }
fn each(app: &AppHandle, list: Vec<PathBuf>, f: impl Fn(&Path) -> R<Option<PathBuf>>) -> Vec<Done> {
    let n = list.len();
    list.into_iter().enumerate().map(|(i, path)| { let r = f(&path); let _ = app.emit("progress", (i + 1, n)); match r { Ok(to) => Done { path, ok: true, to, error: None }, Err(e) => Done { path, ok: false, to: None, error: Some(e) } } }).collect()
}
#[tauri::command(async)]
fn has_bin(dir: PathBuf) -> bool { files::has_bin(&dir) }
#[tauri::command(async)]
fn keep_on_pc(app: AppHandle, name: String) -> R<PathBuf> {
    let clean: String = name.chars().filter(|c| !r#"<>:"/\|?*"#.contains(*c)).collect(); let d = pictures(&app)?.join("Removed by Selenium").join(if clean.trim().is_empty() { "Photos" } else { clean.trim() });
    fs::create_dir_all(&d).map_err(|e| files::why(&e))?; Ok(d)
}
#[tauri::command(async)]
fn trash(app: AppHandle, paths: Vec<PathBuf>) -> Vec<Done> { each(&app, paths, |p| files::recycle(p).map(|_| None)) }
/// Permanent. The page asks twice first, and this refuses any drive that has a Recycle Bin.
#[tauri::command(async)]
fn erase(app: AppHandle, paths: Vec<PathBuf>) -> Vec<Done> { each(&app, paths, |p| files::erase(p).map(|_| None)) }
#[derive(Serialize)]
struct Moved { dir: PathBuf, results: Vec<Done> }
#[tauri::command(async)]
fn move_photos(app: AppHandle, paths: Vec<PathBuf>, dest: PathBuf, own: bool) -> R<Moved> {
    let dir = if own { dest.join(files::SEPARATION) } else { dest }; fs::create_dir_all(&dir).map_err(|e| files::why(&e))?;
    let results = each(&app, paths, |p| files::move_into(p, &dir).map(Some)); Ok(Moved { dir, results })
}
#[tauri::command(async)]
fn put_back(app: AppHandle, pairs: Vec<(PathBuf, PathBuf)>) -> Vec<Done> {
    let to: std::collections::HashMap<_, _> = pairs.iter().cloned().collect(); each(&app, pairs.into_iter().map(|p| p.0).collect(), |p| files::move_file(p, &to[p]).map(|_| Some(to[p].clone())))
}
#[tauri::command(async)]
fn show(path: PathBuf) { files::os::show(&path) }

#[tauri::command(async)]
fn dims(path: PathBuf) -> R<(u32, u32)> { photo::dims(&path) }

/* ---------- editing ---------- */
fn pack(json: &impl Serialize, parts: &[&[u8]]) -> Response {
    let j = serde_json::to_vec(json).unwrap(); let mut out = Vec::with_capacity(4 + j.len() + parts.iter().map(|p| p.len()).sum::<usize>());
    out.extend((j.len() as u32).to_le_bytes()); out.extend(j); for p in parts { out.extend(*p); } Response::new(out)
}
#[derive(Serialize)]
struct Info { w: u32, h: u32, sw: usize, sh: usize, white: f32, washed: bool, bias: f32, sky: bool, bottom: f32, soft: [usize; 2], auto: engine::Adj }
#[tauri::command(async)]
fn open_photo(state: State<App>, path: PathBuf) -> R<Response> {
    *state.open.lock().unwrap() = None;
    let s = photo::load_small(&path, PREVIEW)?; let bias = photo::exposure_bias(&s.meta.exif); let (w, h) = (s.w, s.h); let clean = photo::small_rgba(s.img);
    let m = engine::measure(&clean); let guides = engine::guides(&clean);
    let info = Info { w, h, sw: clean.w, sh: clean.h, white: m.white, washed: m.washed, bias, sky: !guides.sky.px.is_empty(), bottom: guides.bottom, soft: [guides.soft.w, guides.soft.h], auto: engine::auto_adjust(&m) };
    let r = pack(&info, &[&clean.px, &guides.soft.px, &guides.sky.px]);
    *state.open.lock().unwrap() = Some(Open { path, fixed: Rgba::default(), clean, guides, mask: None, rim: Gray::default(), seen: None }); Ok(r)
}
#[tauri::command(async)]
fn close_photo(state: State<App>) { *state.open.lock().unwrap() = None; }
/// The preview with these fixes on it.
#[tauri::command(async)]
fn set_fixes(state: State<App>, fixes: Vec<engine::Fix>) -> R<Response> {
    let mut g = state.open.lock().unwrap(); let o = g.as_mut().ok_or("No photo is open.")?;
    if fixes.is_empty() { o.fixed = Rgba::default(); return Ok(Response::new(o.clean.px.clone())); }
    let mut img = o.clean.clone(); engine::apply_fixes(&mut img, &fixes); let out = img.px.clone(); o.fixed = img; Ok(Response::new(out))
}
#[tauri::command(async)]
fn snap(state: State<App>, points: Vec<[f32; 2]>) -> R<Vec<[f32; 2]>> { let g = state.open.lock().unwrap(); let o = g.as_ref().ok_or("No photo is open.")?; Ok(engine::snap(o.seen.as_ref().unwrap_or(&o.clean), &points)) }
#[tauri::command(async)]
fn auto_style(state: State<App>) -> R<Vec<engine::Style>> { let g = state.open.lock().unwrap(); let o = g.as_ref().ok_or("No photo is open.")?; Ok(engine::styles(if o.fixed.px.is_empty() { &o.clean } else { &o.fixed })) }
/// Marks the main thing in the photo, or the next guess. The first byte says how many guesses there are; nothing at all means none.
#[tauri::command(async)]
fn find_object(state: State<App>, turn: usize) -> R<Response> { let g = state.open.lock().unwrap(); let o = g.as_ref().ok_or("No photo is open.")?; Ok(Response::new(selenium::select::find(&o.clean, turn).map_or(vec![], |(m, n)| [vec![n as u8], selenium::select::pack(&m)].concat()))) }
#[tauri::command(async)]
fn smart_brush(state: State<App>, points: Vec<[f32; 2]>, width: f32) -> R<Response> { let g = state.open.lock().unwrap(); let o = g.as_ref().ok_or("No photo is open.")?; Ok(Response::new(selenium::select::brush(o.seen.as_ref().unwrap_or(&o.clean), &points, width).map_or(vec![], |m| selenium::select::pack(&m)))) }
/// Turns the strong contrast view on or off. While it is on, the brush and the outline follow the faint edges it shows.
#[tauri::command(async)]
fn reveal(state: State<App>, on: bool) -> R<Response> {
    let mut g = state.open.lock().unwrap(); let o = g.as_mut().ok_or("No photo is open.")?; o.seen = on.then(|| selenium::select::reveal(&o.clean)); Ok(Response::new(o.seen.as_ref().map_or(vec![], selenium::select::calm)))
}
/// The marked object as one byte per preview pixel, then a half-size blur of it, or nothing.
#[tauri::command]
fn set_mask(state: State<App>, request: tauri::ipc::Request) -> R<()> {
    let sent; let b = match request.body() { tauri::ipc::InvokeBody::Raw(b) => b, tauri::ipc::InvokeBody::Json(j) => { sent = serde_json::from_value::<Vec<u8>>(j.clone()).map_err(|_| "The object could not be read.")?; &sent } }; // some web views can only send lists
    let mut g = state.open.lock().unwrap(); let o = g.as_mut().ok_or("No photo is open.")?;
    let (w, h) = (o.clean.w, o.clean.h); let (rw, rh) = (w.div_ceil(2), h.div_ceil(2)); let ok = b.len() == w * h + rw * rh;
    o.mask = ok.then(|| Gray { w, h, px: b[..w * h].to_vec() }); o.rim = if ok { Gray { w: rw, h: rh, px: b[w * h..].to_vec() } } else { Gray::default() }; Ok(())
}
#[derive(Serialize)]
struct Saved { photo: Photo, kept: Option<PathBuf> }
#[tauri::command(async)]
fn save(app: AppHandle, window: WebviewWindow, state: State<App>, edit: Edit, mode: String, name: Option<String>) -> R<Option<Saved>> {
    let (path, mut small, guides, mask, rim) = { let g = state.open.lock().unwrap(); let o = g.as_ref().ok_or("No photo is open.")?; (o.path.clone(), if edit.fixes.is_empty() { Rgba::default() } else { o.clean.clone() }, o.guides.clone(), o.mask.clone(), o.rim.clone()) };
    let dir = path.parent().ok_or("That folder is missing.")?; let stem = path.file_stem().unwrap_or_default().to_string_lossy().into_owned(); let e = photo::save_ext(&path);
    let typed = name.map(|n| files::safe_name(&n)).transpose()?.filter(|n| *n != stem);
    let mut target = files::free(dir, &match &typed { Some(n) => format!("{n}.{e}"), None => format!("{stem} edited.{e}") });
    if mode == "as" || mode == "move" {
        let pick = match test_pick() { Some(v) => v.into_iter().next(), None => dialog(&window, "Save your photo").set_directory(dir).set_file_name(files::name(&target)).add_filter("Photo", &[e]).save_file() };
        match pick { Some(p) => target = p, None => return Ok(None) }
        if files::same_file(&target, &path) { return Err("Nothing was changed. That is where the original already is, so pick another folder or name.".into()); }
    }
    if mode == "replace" && !(photo::is_jpeg(&path) || photo::ext(&path) == "png") { return Err("This kind of file can't be replaced. Save a copy instead.".into()); }
    let (mut full, meta) = photo::load(&path)?;
    for plan in engine::apply_fixes(&mut small, &edit.fixes) { engine::carry_out(&mut full, &plan); }
    let out = engine::render(&full, &edit, &guides, mask.as_ref().map(|m| (m, &rim))); drop(full); let bytes = photo::encode(&out, meta, e)?; drop(out);
    let kept = if mode == "replace" { target = match &typed { Some(n) => dir.join(format!("{n}.{}", path.extension().unwrap_or_default().to_string_lossy())), None => path.clone() }; let k = files::replace(&path, &target, &bytes, &pictures(&app)?.join("Originals kept by Selenium"))?; state.cache.lock().unwrap().clear(); k } else if mode == "move" { files::relocate(&path, &target, &bytes, &pictures(&app)?.join("Originals kept by Selenium"))? } else { fs::write(&target, bytes).map_err(|e| files::why(&e))?; None };
    Ok(Some(Saved { photo: files::describe(&target)?, kept }))
}
#[derive(Serialize)]
struct Batch { done: usize, bad: Vec<String>, first: Option<PathBuf> }
/// Fixes many photos, saving copies in an "Edited" folder beside them.
#[tauri::command(async)]
fn fix_all(app: AppHandle, state: State<App>, paths: Vec<PathBuf>, edit: Option<Edit>, style: bool) -> Batch {
    state.stop.store(false, SeqCst); let n = paths.len(); let count = AtomicUsize::new(0); let first = Mutex::new(None);
    let one = |p: &PathBuf| -> R<()> {
        let small = photo::small_rgba(photo::load_small(p, 900)?.img);
        let e = match &edit { Some(e) => e.clone(), None if style => engine::auto_style(&small)[0].edit(), None => Edit { adj: engine::auto_adjust(&engine::measure(&small)), ..Default::default() } };
        let g = engine::guides(&small); drop(small); let (full, meta) = photo::load(p)?; let out = engine::render(&full, &e, &g, None); drop(full);
        let x = photo::save_ext(p); let bytes = photo::encode(&out, meta, x)?; drop(out);
        let dir = p.parent().ok_or("That folder is missing.")?.join("Edited"); fs::create_dir_all(&dir).map_err(|e| files::why(&e))?;
        let to = files::free(&dir, &format!("{}.{x}", p.file_stem().unwrap_or_default().to_string_lossy())); fs::write(&to, bytes).map_err(|e| files::why(&e))?; first.lock().unwrap().get_or_insert(to); Ok(())
    };
    // Two at a time: quick, without filling up memory.
    let next = AtomicUsize::new(0); let bad = Mutex::new(vec![]); let done = AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| loop {
        let i = next.fetch_add(1, SeqCst); if i >= n || state.stop.load(SeqCst) { break; }
        match one(&paths[i]) { Ok(()) => { done.fetch_add(1, SeqCst); } Err(_) => bad.lock().unwrap().push(files::name(&paths[i])) }
        let _ = app.emit("progress", (count.fetch_add(1, SeqCst) + 1, n));
    }); });
    Batch { done: done.into_inner(), bad: bad.into_inner().unwrap(), first: first.into_inner().unwrap() }
}
#[tauri::command]
fn stop(state: State<App>) { state.stop.store(true, SeqCst); }

/* ---------- window ---------- */
#[tauri::command]
fn set_dirty(state: State<App>, on: bool) { state.dirty.store(on, SeqCst); }
#[tauri::command]
fn win(window: WebviewWindow, state: State<App>, act: String) {
    let _ = match act.as_str() { "min" => window.minimize(), "max" => if window.is_maximized().unwrap_or(false) { window.unmaximize() } else { window.maximize() }, "quit" => { state.dirty.store(false, SeqCst); window.close() } _ => window.close() };
}

/// Both windows share one browser process, so they need the same settings.
fn window<'a>(app: &'a AppHandle, label: &str, page: &str) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let mut w = tauri::WebviewWindowBuilder::new(app, label, tauri::WebviewUrl::App(page.into())).shadow(true).background_color(tauri::window::Color(5, 7, 11, 255));
    #[cfg(target_os = "macos")] { w = w.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true); }
    #[cfg(not(target_os = "macos"))] { w = w.decorations(false); }
    #[cfg(feature = "smoke")] if label == "main" { if let Ok(s) = std::env::var("SELENIUM_SMOKE") { w = w.initialization_script(std::fs::read_to_string(s).expect("smoke script")); } }
    if let Some(d) = std::env::var_os("SELENIUM_TEST_PROFILE") { w = w.data_directory(d.into()); }
    if let Ok(a) = std::env::var("SELENIUM_TEST_ARGS") { w = w.additional_browser_args(&a); }
    w
}
#[tauri::command]
async fn open_guides(app: AppHandle) -> R<()> {
    if let Some(w) = app.get_webview_window("guide") { let _ = w.unminimize(); return w.set_focus().map_err(|e| e.to_string()); }
    window(&app, "guide", "guide.html").title("Selenium guides").inner_size(980., 760.).min_inner_size(720., 520.).build().map(|_| ()).map_err(|e| e.to_string())
}
/// A "Try it" button in the guides: do it to the photo in the main window.
#[tauri::command]
fn guide_try(app: AppHandle, what: serde_json::Value) { if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.set_focus(); let _ = app.emit_to("main", "guide-try", what); } }

fn picture(app: &AppHandle, uri: &tauri::http::Uri) -> Option<(Vec<u8>, &'static str)> {
    let q = uri.query()?; let get = |k: &str| q.split('&').find_map(|p| p.strip_prefix(k)).map(|v| percent_encoding::percent_decode_str(v).decode_utf8_lossy().into_owned());
    let (p, s): (_, u32) = (PathBuf::from(get("p=")?), get("s=")?.parse().ok()?); let state = app.state::<App>();
    if let Some(c) = state.cache.lock().unwrap().iter().find(|c| c.0 == q) { return Some((c.1.clone(), c.2)); }
    if !photo::is_photo(&p) { return None; }
    let (b, t) = photo::preview_file(&p, s.clamp(64, 2400)).ok()?;
    let mut c = state.cache.lock().unwrap(); c.push_back((q.into(), b.clone(), t)); let mut total: usize = c.iter().map(|c| c.1.len()).sum(); while total > 24_000_000 { total -= c.pop_front().unwrap().1.len(); }
    Some((b, t))
}

/// The usual Mac menu, except that Quit goes through the window, so unsaved edits are asked about.
#[cfg(target_os = "macos")]
fn menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem as P, Submenu}; let line = P::separator(app)?;
    Menu::with_items(app, &[
        &Submenu::with_items(app, "Selenium", true, &[&P::about(app, None, None)?, &line, &P::hide(app, None)?, &P::hide_others(app, None)?, &line, &MenuItem::with_id(app, "quit", "Quit Selenium", true, Some("Cmd+Q"))?])?,
        &Submenu::with_items(app, "Edit", true, &[&P::undo(app, None)?, &P::redo(app, None)?, &line, &P::cut(app, None)?, &P::copy(app, None)?, &P::paste(app, None)?, &P::select_all(app, None)?])?,
        &Submenu::with_items(app, "Window", true, &[&P::minimize(app, None)?, &P::fullscreen(app, None)?])?,
    ])
}

/// Lets tests/smoke.js drive the app from the inside, on systems where nothing can drive it from the outside.
#[cfg(feature = "smoke")]
#[tauri::command(async)]
fn smoke(app: AppHandle, what: String, value: String) -> R<bool> {
    let file = |k: &str| std::env::var_os(k).map(PathBuf::from).ok_or(k.to_string()); let e = |e: std::io::Error| e.to_string();
    match what.as_str() {
        "pick" => fs::write(file("SELENIUM_TEST_PICK")?, value).map_err(e)?,
        "window" => return Ok(app.get_webview_window(&value).is_some_and(|w| w.is_visible().unwrap_or(false))),
        "exists" => return Ok(Path::new(&value).exists()),
        "shot" => { let to = file("SELENIUM_SMOKE_OUT")?.join(format!("{value}.png")); let mut c = if cfg!(target_os = "macos") { let mut c = std::process::Command::new("screencapture"); c.arg("-x"); c } else { let mut c = std::process::Command::new("import"); c.args(["-window", "root"]); c }; let _ = c.arg(to).output(); }
        "close" => app.get_webview_window("main").unwrap().close().map_err(|e| e.to_string())?,
        _ => { fs::write(file("SELENIUM_SMOKE_OUT")?.join("result.txt"), value).map_err(e)?; app.exit(0) }
    } Ok(true)
}

fn main() {
    #[cfg(windows)] files::os::name_app();
    // With NVIDIA's driver the faster way of drawing often leaves the window blank on Linux.
    #[cfg(target_os = "linux")] if Path::new("/proc/driver/nvidia").exists() && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() { std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1"); }
    let builder = tauri::Builder::default();
    let builder = if std::env::var_os("SELENIUM_TEST_PICK").is_none() { builder.plugin(tauri_plugin_single_instance::init(|app, _, _| if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.set_focus(); })) } else { builder };
    builder.manage(App::default())
        .register_asynchronous_uri_scheme_protocol("sel", |ctx, req, reply| {
            let app = ctx.app_handle().clone();
            rayon::spawn_fifo(move || { let r = picture(&app, req.uri()); let b = tauri::http::Response::builder().header("access-control-allow-origin", "*"); reply.respond(match r { Some((b2, t)) => b.header("content-type", t).header("cache-control", "max-age=3600").body(b2), None => b.status(415).body(vec![]) }.unwrap()); });
        })
        .invoke_handler(tauri::generate_handler![pick_folder, scan, pick_photos, dropped, pick_destination, has_bin, keep_on_pc, trash, erase, move_photos, put_back, show, dims, open_photo, close_photo, set_fixes, snap, find_object, smart_brush, reveal, auto_style, set_mask, save, fix_all, stop, set_dirty, win, open_guides, guide_try, #[cfg(feature = "smoke")] smoke])
        .setup(|app| {
            #[cfg(target_os = "macos")] { app.set_menu(menu(app.handle())?)?; app.on_menu_event(|app, e| if e.id() == "quit" { match app.get_webview_window("main") { Some(w) => { let _ = w.close(); } None => app.exit(0) } }); }
            window(app.handle(), "main", "index.html").title("Selenium").inner_size(1280., 840.).min_inner_size(940., 640.).build()?; Ok(())
        })
        .on_window_event(|w, e| if w.label() == "main" { match e {
            tauri::WindowEvent::CloseRequested { api, .. } => if w.state::<App>().dirty.load(SeqCst) { api.prevent_close(); let _ = w.emit_to("main", "ask-close", ()); },
            tauri::WindowEvent::Destroyed => w.app_handle().exit(0), // the guides close with the app
            _ => {}
        } })
        .run(tauri::generate_context!()).expect("Selenium could not start");
}
