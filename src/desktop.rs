//! The window on macOS, Windows and Linux: one web view for the bar, one for every open tab.
use dino::{Browser, CSP, Msg, Nav, Shell, asset, browser::KEYS, store::Data};
use std::{borrow::Cow, cell::{Cell, RefCell}, collections::HashMap, path::{Path, PathBuf}};
use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy}, window::{Window, WindowBuilder}};
use wry::{NewWindowResponse, PageLoadEvent, PermissionResponse, WebContext, WebView, WebViewBuilder, http::Response};
#[cfg(not(target_os = "linux"))]
use wry::{Rect, dpi::{LogicalPosition, LogicalSize as Size}};

#[cfg(target_os = "linux")]
#[path = "native/linux.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "native/mac.rs"]
mod native;
#[cfg(windows)]
#[path = "native/win.rs"]
mod native;

type Proxy = EventLoopProxy<Msg>;
/// How busy the processor was since the last look, in percent. The first look has nothing to compare with.
fn busy(last: &std::sync::Mutex<(u32, u32)>, work: u32, idle: u32) -> serde_json::Value {
    let old = std::mem::replace(&mut *last.lock().unwrap(), (work, idle));
    let (w, i) = (work.wrapping_sub(old.0) as f64, idle.wrapping_sub(old.1) as f64);
    if old == (0, 0) || w + i < 1.0 { serde_json::Value::Null } else { ((w * 100.0 / (w + i)).round() as u32).into() }
}
const BAR: u32 = 88;
/// The gap between two pages side by side.
const GAP: f64 = 6.0;

struct Desk {
    window: Window, bar: Option<WebView>, tabs: HashMap<u32, WebView>, shown: u32, awake: Vec<u32>, ctx: WebContext, proxy: Proxy, dir: PathBuf,
    height: u32, top: u32, left: u32, right: u32, pair: Option<(u32, u32)>, list: Option<WebView>, ai: Option<WebView>, shields: RefCell<HashMap<u32, bool>>, pick: RefCell<Option<muda::Menu>>, menu: Option<muda::Menu>, popup: Option<muda::Menu>,
    #[cfg(target_os = "linux")]
    stage: native::Stage,
}

fn serve(path: &str) -> Response<Cow<'static, [u8]>> {
    let (kind, body) = asset(path);
    Response::builder().header("Content-Type", kind).header("Content-Security-Policy", CSP).header("X-Content-Type-Options", "nosniff").body(Cow::Borrowed(body)).unwrap()
}
/// A free name in the Downloads folder.
pub fn downloads() -> PathBuf {
    let d = dirs::download_dir().or_else(|| Some(dirs::home_dir()?.join("Downloads"))).unwrap_or_else(|| ".".into());
    let _ = std::fs::create_dir_all(&d);
    d
}
pub fn free(dir: &Path, name: &str) -> PathBuf {
    let name: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
    let name = name.trim_matches(['.', ' ']);
    let name = if name.is_empty() { "download" } else { name };
    let (stem, ext) = match name.rsplit_once('.') { Some((s, e)) if !s.is_empty() => (s, format!(".{e}")), _ => (name, String::new()) };
    (0..).map(|i| dir.join(if i == 0 { format!("{stem}{ext}") } else { format!("{stem} ({i}){ext}") })).find(|p| !p.exists()).unwrap()
}

impl Desk {
    fn size(&self) -> (f64, f64) { let s = self.window.inner_size().to_logical::<f64>(self.window.scale_factor()); (s.width, s.height) }
    #[cfg(not(target_os = "linux"))]
    fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect { Rect { position: LogicalPosition::new(x, y).into(), size: Size::new(w.max(1.0), h.max(1.0)).into() } }
    /// Where a page goes: (x, y, width, height).
    fn place(&self, id: u32) -> (f64, f64, f64, f64) {
        let (w, h) = self.size();
        let (x, y) = (self.left as f64, self.top as f64);
        let (w, h) = ((w - x - self.right as f64).max(1.0), (h - y).max(1.0));
        match self.pair { Some((a, b)) if a == id || b == id => { let half = ((w - GAP) / 2.0).floor(); (if a == id { x } else { x + half + GAP }, y, if a == id { half } else { w - half - GAP }, h) } _ => (x, y, w, h) }
    }
    fn seen(&self, id: u32) -> bool { id == self.shown || self.pair.is_some_and(|p| p.0 == id || p.1 == id) }
    #[cfg(not(target_os = "linux"))]
    fn layout(&self) {
        let (w, h) = self.size();
        let (top, side) = (self.top as f64, (h - self.top as f64).max(1.0));
        if let Some(v) = &self.list { let _ = v.set_bounds(Self::rect(0.0, top, self.left as f64, side)); }
        if let Some(v) = &self.ai { let _ = v.set_bounds(Self::rect(w - self.right as f64, top, self.right as f64, side)); }
        if let Some(b) = &self.bar { let _ = b.set_bounds(Self::rect(0.0, 0.0, w, (self.height as f64).min(h))); }
        for (id, v) in &self.tabs {
            let front = self.seen(*id);
            let (x, y, w, h) = self.place(*id);
            // Web engines slow a hidden page down, so a tab an AI works in is moved aside instead.
            if front || self.awake.contains(id) { let _ = v.set_bounds(Self::rect(if front { x } else { -20000.0 }, y, w, h)); let _ = v.set_visible(true); } else { let _ = v.set_visible(false); }
        }
    }
    #[cfg(target_os = "linux")]
    fn layout(&self) {
        let (w, h) = self.size();
        // A page an AI works in lies under the one in front, not in the gap between two.
        self.stage.layout(&self.tabs, &|id| { let (x, y, pw, ph) = self.place(if self.seen(id) { id } else { self.shown }); (x as i32, y as i32, (w - x - pw) as i32, (h - y - ph) as i32) }, &|id| self.seen(id), &self.awake, self.height.min(h as u32), self.top, self.left, self.right)
    }
    fn post(&self) -> impl Fn(Msg) + Clone + 'static { let p = self.proxy.clone(); move |m| { let _ = p.send_event(m); } }

    /// The tab list or the AI panel. Each is a small page of Dino's own, made only while it is open.
    fn panel(&mut self, name: &str) -> Option<WebView> {
        let post = self.post();
        let b = WebViewBuilder::new_with_web_context(&mut self.ctx);
        let b = if cfg!(target_os = "linux") { b } else { b.with_custom_protocol("dino".into(), |_, r| serve(r.uri().path())) };
        let b = b.with_url(format!("dino://localhost/side#{name}")).with_initialization_script(format!("window.KEYS={KEYS}")).with_accept_first_mouse(true).with_autoplay(false)
            .with_navigation_handler(|u| u.starts_with(dino::HOME) || u.starts_with("dino://"))
            .with_ipc_handler(move |r| post(Msg::Bar(r.into_body())));
        let b = native::common(b, &self.dir);
        #[cfg(not(target_os = "linux"))]
        let v = b.with_bounds(Self::rect(0.0, self.top as f64, 1.0, 1.0)).build_as_child(&self.window);
        #[cfg(target_os = "linux")]
        let v = self.stage.build_panel(b, name == "tabs");
        let v = v.ok()?;
        native::under(&v, self.bar.as_ref());
        Some(v)
    }
    fn reshield(&self) { for (id, on) in &*self.shields.borrow() { if let Some(v) = self.tabs.get(id) { native::shield(v, *id, *on) } } }

    fn make_bar(&mut self) {
        let post = self.post();
        let b = WebViewBuilder::new_with_web_context(&mut self.ctx).with_custom_protocol("dino".into(), |_, r| serve(r.uri().path())).with_url("dino://localhost/bar")
            .with_initialization_script(format!("window.KEYS={KEYS}")).with_accept_first_mouse(true)
            .with_autoplay(false) // The same as in the tabs: WebView2 refuses a second view with other options.
            .with_navigation_handler(|u| u.starts_with(dino::HOME) || u.starts_with("dino://"))
            .with_ipc_handler(move |r| post(Msg::Bar(r.into_body())));
        let b = native::common(b, &self.dir);
        #[cfg(not(target_os = "linux"))]
        let v = { let (w, _) = self.window.inner_size().to_logical::<f64>(self.window.scale_factor()).into(); b.with_bounds(Self::rect(0.0, 0.0, w, BAR as f64)).build_as_child(&self.window) };
        #[cfg(target_os = "linux")]
        let v = self.stage.build_bar(b);
        let v = v.expect("the system web view did not start");
        native::prepare(&v, self.proxy.clone(), &self.dir);
        self.bar = Some(v);
    }
}

impl Shell for Desk {
    fn open(&mut self, tab: u32, url: &str, private: bool, agent: &str) {
        #[cfg(feature = "trace")]
        dino::trace(format!("open {tab} {url}"));
        let post = self.post();
        let p = [(); 9].map(|_| post.clone());
        let [p1, p2, p3, p4, p5, p6, p7, p8, _] = p;
        #[cfg(not(target_os = "linux"))]
        let (folder, (x, y, w, h)) = (downloads(), self.place(tab));
        let mut alone;
        let ctx = if private && !cfg!(windows) { alone = WebContext::new(None); &mut alone } else { &mut self.ctx };
        let b = WebViewBuilder::new_with_web_context(ctx);
        // WebKitGTK takes a protocol once per context, and the bar has registered it in the shared one.
        let b = if cfg!(target_os = "linux") && !private { b } else { b.with_custom_protocol("dino".into(), |_, r| serve(r.uri().path())) };
        let b = b.with_url(url).with_incognito(private)
            .with_initialization_script_for_main_only(agent, false).with_back_forward_navigation_gestures(true).with_devtools(true).with_clipboard(true).with_autoplay(false).with_visible(false)
            .with_ipc_handler(move |r| { let from = r.uri().to_string(); p1(Msg::Page(tab, r.into_body(), from)) })
            .with_on_page_load_handler(move |e, u| p2(match e { PageLoadEvent::Started => Msg::Started(tab, u), PageLoadEvent::Finished => Msg::Finished(tab) }))
            .with_document_title_changed_handler(move |t| p3(Msg::Title(tab, t)))
            .with_navigation_handler(move |u| {
                let scheme = u.split(':').next().unwrap_or("").to_lowercase();
                if ["http", "https", "about", "data", "blob", "file", "dino", "javascript", "srcdoc"].contains(&scheme.as_str()) { return true }
                p4(Msg::Outside(tab, u));
                false
            })
            .with_new_window_req_handler(move |u, f| {
                // A sized popup is usually a sign-in window that talks back to its page, so it stays a real one.
                if f.size.is_some() && (u.starts_with("http") || u.is_empty() || u == "about:blank") { return NewWindowResponse::Allow }
                p5(Msg::NewTab(tab, u));
                NewWindowResponse::Deny
            })
            .with_permission_handler(|_| PermissionResponse::Default);
        // The library hands WebKitGTK a bare path where it wants a file: address, so Linux has its own handler in native/linux.rs.
        #[cfg(not(target_os = "linux"))]
        let b = b.with_download_started_handler(move |u, path| {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").into());
                *path = free(&folder, &name);
                p6(Msg::Download(tab, u, path.clone()));
                true
            })
            .with_download_completed_handler(move |u, path, ok| p7(Msg::Downloaded(u, path, ok)));
        let b = native::common(b, &self.dir);
        #[cfg(not(target_os = "linux"))]
        let v = b.with_bounds(Self::rect(x, y, w, h)).build_as_child(&self.window);
        #[cfg(target_os = "linux")]
        let v = self.stage.build_tab(b);
        match v {
            Ok(v) => { native::tab(&v, tab, self.proxy.clone()); native::under(&v, self.bar.as_ref()); #[cfg(windows)] if let Some(t) = THEME.get() { native::theme([&v].into_iter(), Some(t)) } self.tabs.insert(tab, v); self.layout() }
            Err(e) => p8(Msg::Broken(tab, format!("the web view did not start: {e}"))),
        }
    }
    fn close(&mut self, tab: u32) { self.shields.borrow_mut().remove(&tab); if let Some(v) = self.tabs.remove(&tab) { native::forget(&v); #[cfg(target_os = "linux")] self.stage.drop_tab(&v); } }
    fn front(&mut self, tab: u32, pair: Option<(u32, u32)>, awake: &[u32]) {
        let new = self.shown != tab;
        self.shown = tab;
        self.awake = awake.into();
        self.pair = pair;
        self.layout();
        if new && let Some(v) = self.tabs.get(&tab) { let _ = v.focus(); }
    }
    fn load(&mut self, tab: u32, url: &str) { #[cfg(feature = "trace")] dino::trace(format!("load {tab} {url}")); if let Some(v) = self.tabs.get(&tab) { let _ = v.load_url(url); } }
    fn nav(&mut self, tab: u32, nav: Nav) {
        let Some(v) = self.tabs.get(&tab) else { return };
        let _ = match nav { Nav::Back => v.go_back(), Nav::Forward => v.go_forward(), Nav::Reload => v.reload(), Nav::Stop => v.evaluate_script("window.stop()") };
    }
    fn can(&self, tab: u32) -> (bool, bool) { self.tabs.get(&tab).map_or((false, false), |v| (v.can_go_back().unwrap_or(false), v.can_go_forward().unwrap_or(false))) }
    fn url(&self, tab: u32) -> Option<String> { self.tabs.get(&tab)?.url().ok() }
    fn js(&self, tab: u32, code: &str) { if let Some(v) = self.tabs.get(&tab) { let _ = v.evaluate_script(code); } }
    fn bar(&self, code: &str) { if let Some(b) = &self.bar { let _ = b.evaluate_script(code); } }
    fn all(&self, code: &str) { for v in [&self.bar, &self.list, &self.ai].into_iter().flatten() { let _ = v.evaluate_script(code); } }
    fn frame(&mut self, left: u32, right: u32, top: u32) {
        (self.left, self.right, self.top, self.height) = (left, right, top, top);
        for (name, on) in [("tabs", left > 0), ("ai", right > 0)] {
            let have = if name == "tabs" { &self.list } else { &self.ai }.is_some();
            if on == have { continue }
            let v = if on { self.panel(name) } else { None };
            let old = std::mem::replace(if name == "tabs" { &mut self.list } else { &mut self.ai }, v);
            #[cfg(target_os = "linux")]
            if let Some(v) = &old { self.stage.drop_tab(v) }
            drop(old);
        }
        self.layout();
    }
    fn shield(&self, tab: u32, on: bool) { if self.shields.borrow_mut().insert(tab, on) != Some(on) && let Some(v) = self.tabs.get(&tab) { native::shield(v, tab, on) } }
    fn theme(&self, name: &str) {
        let t = match name { "light" => Some(tao::window::Theme::Light), "dark" => Some(tao::window::Theme::Dark), _ => None };
        self.window.set_theme(t);
        #[cfg(windows)]
        native::theme(self.tabs.values().chain([&self.bar, &self.list, &self.ai].into_iter().flatten()), t);
        THEME.set(t);
    }
    fn pick(&self, items: &[(String, String)]) {
        let m = muda::Menu::new();
        for (id, label) in items { let _ = if id.is_empty() { m.append(&muda::PredefinedMenuItem::separator()) } else { m.append(&muda::MenuItem::with_id(id.as_str(), label, true, None)) }; }
        *self.pick.borrow_mut() = Some(m);
        // Shown from the event loop: on Windows a menu holds its caller until it closes.
        let _ = self.proxy.send_event(Msg::Command("_pick".into()));
    }
    fn grow(&mut self, h: u32) { self.height = h.max(self.top); self.layout() }
    fn focus(&self, bar: bool) { if let Some(v) = if bar { self.bar.as_ref() } else { self.tabs.get(&self.shown) } { let _ = v.focus(); } }
    fn zoom(&self, tab: u32, z: f64) { if let Some(v) = self.tabs.get(&tab) { let _ = v.zoom(z); } }
    fn print(&self, tab: u32) { if let Some(v) = self.tabs.get(&tab) { let _ = v.print(); } }
    fn devtools(&self, tab: u32) { if let Some(v) = self.tabs.get(&tab) { if v.is_devtools_open() { v.close_devtools() } else { v.open_devtools() } } }
    fn shot(&self, tab: u32, id: u64) { let p = self.post(); match self.tabs.get(&tab) { Some(v) => native::shot(v, Box::new(move |r| p(Msg::Shot(id, r)))), None => p(Msg::Shot(id, Err("no tab".into()))) } }
    fn title(&self, t: &str) { self.window.set_title(if t.is_empty() { "Dino" } else { t }) }
    fn menu(&self, label: &dyn Fn(&str) -> String, popup: bool) {
        // Menus belong to the window and are kept there: see `keep_menu`.
        MENU.with(|m| m.set(Some((popup, menu(label, popup)))));
        let _ = self.proxy.send_event(Msg::Command("_menu".into()));
    }
    fn clear(&self) { if let Some(b) = &self.bar { let _ = b.clear_all_browsing_data(); } }
    fn sys(&self) -> serde_json::Value { native::sys() }
    fn system(&self, what: &str, reveal: bool) { native::system(what, reveal) }
    fn drag(&self) { let _ = self.window.drag_window(); }
    fn quit(&mut self) { self.tabs.clear(); std::process::exit(0) }
}

thread_local! { static THEME: Cell<Option<tao::window::Theme>> = const { Cell::new(None) }; static MENU: Cell<Option<(bool, muda::Menu)>> = const { Cell::new(None) }; }

fn menu(label: &dyn Fn(&str) -> String, popup: bool) -> muda::Menu {
    use muda::{Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    let mac = cfg!(target_os = "macos");
    let item = |id: &str, key: &str| MenuItem::with_id(id, label(id), true, if key.is_empty() || !mac && !popup { None } else { key.replace("Cmd", if mac { "Cmd" } else { "Ctrl" }).parse().ok() });
    let m = Menu::new();
    let line = P::separator;
    if popup {
        for g in [&[("new", "Cmd+T"), ("private", "Cmd+Shift+N"), ("reopen", "Cmd+Shift+T")][..], &[("history", ""), ("bookmarks", ""), ("downloads", ""), ("flows", "")], &[("record", ""), ("find", "Cmd+F"), ("print", "Cmd+P"), ("zoomin", ""), ("zoomout", ""), ("devtools", "")], &[("palette", "Cmd+K"), ("panel", ""), ("vertical", ""), ("split", ""), ("reader", if cfg!(target_os = "macos") { "Cmd+Shift+R" } else { "F9" })], &[("others", ""), ("settings", "")]] {
            for (id, k) in g { let _ = m.append(&item(id, k)); }
            if g[0].0 != "others" { let _ = m.append(&line()); }
        }
        return m;
    }
    let sub = |name: &str, items: &[(&str, &str)]| { let s = Submenu::new(label(name), true); for (id, k) in items { if id.is_empty() { let _ = s.append(&line()); } else { let _ = s.append(&item(id, k)); } } s };
    let app = Submenu::new("Dino", true);
    let _ = app.append_items(&[&P::about(None, Some(muda::AboutMetadata { version: Some(env!("CARGO_PKG_VERSION").into()), ..Default::default() })), &line(), &item("settings", "Cmd+,"), &line(), &P::services(None), &line(), &P::hide(None), &P::hide_others(None), &P::show_all(None), &line(), &item("quit", "Cmd+Q")]);
    let edit = Submenu::new(label("m_edit"), true);
    let _ = edit.append_items(&[&P::undo(None), &P::redo(None), &line(), &P::cut(None), &P::copy(None), &P::paste(None), &P::select_all(None), &line(), &item("find", "Cmd+F")]);
    let view = sub("m_view", &[("reload", "Cmd+R"), ("", ""), ("zoomin", "Cmd+="), ("zoomout", "Cmd+-"), ("zoom0", "Cmd+0"), ("", ""), ("palette", "Cmd+K"), ("panel", "Cmd+Shift+A"), ("vertical", "Cmd+Shift+L"), ("split", "Cmd+Shift+D"), ("reader", "Cmd+Shift+R"), ("", ""), ("devtools", "Cmd+Alt+I")]);
    let _ = view.append(&P::fullscreen(None));
    let go = sub("m_go", &[("back", "Cmd+["), ("forward", "Cmd+]"), ("home", "Cmd+Shift+H"), ("", ""), ("history", "Cmd+Y"), ("bookmarks", "Cmd+Alt+B"), ("downloads", "Cmd+Shift+J"), ("flows", ""), ("", ""), ("record", "")]);
    let win = Submenu::new(label("m_window"), true);
    let _ = win.append_items(&[&P::minimize(None), &P::maximize(None), &line()]);
    for i in 1..=9 { let _ = win.append(&MenuItem::with_id(format!("tab{i}"), format!("{} {i}", label("tabs")), true, format!("Cmd+{i}").parse().ok())); }
    let _ = m.append_items(&[&app, &sub("m_file", &[("new", "Cmd+T"), ("private", "Cmd+Shift+N"), ("reopen", "Cmd+Shift+T"), ("focus", "Cmd+L"), ("", ""), ("bookmark", "Cmd+D"), ("print", "Cmd+P"), ("", ""), ("others", ""), ("close", "Cmd+W")]), &edit, &view, &go, &win]);
    m
}

impl Desk {
    fn keep_menu(&mut self) {
        let Some((popup, m)) = MENU.with(Cell::take) else { return };
        if popup { native::popup(&m, &self.window); self.popup = Some(m) } else if cfg!(target_os = "macos") { native::install(&m); self.menu = Some(m) }
    }
}

pub fn main(dir: PathBuf, urls: Vec<String>) {
    let ev = EventLoopBuilder::<Msg>::with_user_event().build();
    let proxy = ev.create_proxy();
    #[allow(unused_mut)]
    let mut w = WindowBuilder::new().with_title("Dino").with_inner_size(LogicalSize::new(1280.0, 820.0)).with_min_inner_size(LogicalSize::new(420.0, 320.0));
    #[cfg(target_os = "macos")]
    { use tao::platform::macos::WindowBuilderExtMacOS; w = w.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true).with_traffic_light_inset(tao::dpi::LogicalPosition::new(14.0, 20.0)); }
    #[cfg(not(target_os = "macos"))]
    { w = w.with_window_icon(native::icon()); }
    let window = w.build(&ev).expect("no window");
    let p = std::sync::Mutex::new(proxy.clone());
    let post = std::sync::Arc::new(move |m| { if let Ok(p) = p.lock() { let _ = p.send_event(m); } });
    let p = post.clone();
    muda::MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: muda::MenuEvent| p(Msg::Command(e.id().0.clone())))));
    dino::mcp::serve(post, &dir, 0);
    let p = proxy.clone();
    std::thread::spawn(move || loop { std::thread::sleep(std::time::Duration::from_secs(15)); if p.send_event(Msg::Tick).is_err() { break } });

    #[cfg(target_os = "linux")]
    let stage = native::Stage::new(&window);
    let mut desk = Desk { window, bar: None, tabs: HashMap::new(), shown: 0, awake: vec![], ctx: WebContext::new(Some(dir.join("web"))), proxy, dir: dir.clone(), height: BAR, top: BAR, left: 0, right: 0, pair: None, list: None, ai: None, shields: Default::default(), pick: RefCell::new(None), menu: None, popup: None, #[cfg(target_os = "linux")] stage };
    desk.make_bar();
    let os = if cfg!(target_os = "macos") { "macos" } else if cfg!(windows) { "windows" } else { "linux" };
    let mut b = Browser::new(desk, Data::load(&dir), os);
    b.start(&urls);
    ev.run(move |e, _, flow| {
        *flow = ControlFlow::Wait;
        match e {
            Event::UserEvent(Msg::Command(c)) if c == "_menu" => b.shell.keep_menu(),
            Event::UserEvent(Msg::Command(c)) if c == "_shield" => b.shell.reshield(),
            Event::UserEvent(Msg::Command(c)) if c == "_pick" => if let Some(m) = &*b.shell.pick.borrow() { native::pick(m, &b.shell.window) },
            Event::UserEvent(m) => b.on(m),
            Event::Opened { urls } => for u in urls { b.on(Msg::External(u.to_string())) },
            Event::WindowEvent { event: WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }, .. } => b.shell.layout(),
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } | Event::LoopDestroyed => { b.on(Msg::Save); std::process::exit(0) }
            _ => {}
        }
    });
}
