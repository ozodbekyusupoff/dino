use dino::Msg;
use gtk::{gio, glib, prelude::*};
use muda::ContextMenu;
use std::{collections::HashMap, path::Path};
use tao::{event_loop::EventLoopProxy, platform::unix::WindowExtUnix, window::{Icon, Window}};
use webkit2gtk::{DownloadExt, NetworkError, PolicyDecisionExt, ResponsePolicyDecisionExt, SnapshotOptions, SnapshotRegion, URIRequestExt, URIResponseExt, WebContextExt, WebViewExt};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};

type Proxy = EventLoopProxy<Msg>;
type Shot = Box<dyn Fn(Result<(Vec<u8>, &'static str), String>)>;

/// Pages lie on top of each other and the bar lies on top of them. GTK does the sizes, on X11 and Wayland alike.
pub struct Stage { over: gtk::Overlay, bar: gtk::Box, next: Option<gtk::Box>, base: i32 }
impl Stage {
    pub fn new(w: &Window) -> Self {
        let over = gtk::Overlay::new();
        let bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
        bar.set_valign(gtk::Align::Start);
        bar.set_size_request(-1, 86);
        over.add_overlay(&bar);
        w.default_vbox().expect("no window box").pack_start(&over, true, true, 0);
        over.show_all();
        Self { over, bar, next: None, base: 86 }
    }
    pub fn build_bar(&self, b: WebViewBuilder) -> wry::Result<WebView> { b.build_gtk(&self.bar) }
    pub fn build_tab(&mut self, b: WebViewBuilder) -> wry::Result<WebView> {
        let x = gtk::Box::new(gtk::Orientation::Vertical, 0);
        x.set_margin_top(self.base);
        self.over.add_overlay(&x);
        self.over.reorder_overlay(&self.bar, -1);
        self.next = Some(x.clone());
        b.build_gtk(&x)
    }
    pub fn layout(&self, tabs: &HashMap<u32, WebView>, shown: u32, awake: &[u32], height: u32) {
        self.bar.set_size_request(-1, height as i32);
        for (id, v) in tabs {
            let Some(b) = v.webview().parent() else { continue };
            // A page an AI works in stays drawn under the one in front, so it keeps full speed.
            if *id == shown { let _ = v.set_visible(true); b.show(); self.over.reorder_overlay(&b, -1) } else if awake.contains(id) { let _ = v.set_visible(true); b.show(); self.over.reorder_overlay(&b, 0) } else { b.hide() }
        }
        self.over.reorder_overlay(&self.bar, -1);
    }
    pub fn drop_tab(&self, v: &WebView) { if let Some(b) = v.webview().parent() { self.over.remove(&b) } }
}

pub fn icon() -> Option<Icon> { None }
/// The library always answers "where to save" itself, with a bare path where WebKitGTK wants a file: address. So it gets the address as its path.
pub fn common<'a>(b: WebViewBuilder<'a>, _: &Path) -> WebViewBuilder<'a> {
    b.with_download_started_handler(|_, path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
        let Ok(uri) = glib::filename_to_uri(crate::desktop::free(&crate::desktop::downloads(), &name), None) else { return false };
        *path = uri.as_str().into();
        true
    })
}
pub fn prepare(_: &WebView, _: Proxy) {}
thread_local! { static SEEN: std::cell::RefCell<Vec<(glib::WeakRef<webkit2gtk::WebView>, u32)>> = const { std::cell::RefCell::new(vec![]) }; static CONTEXTS: std::cell::RefCell<Vec<glib::WeakRef<webkit2gtk::WebContext>>> = const { std::cell::RefCell::new(vec![]) }; }
/// Downloads belong to a context, which tabs share, so each context is listened to once.
fn downloads(v: &webkit2gtk::WebView, proxy: &Proxy) {
    let Some(ctx) = v.context() else { return };
    if CONTEXTS.with_borrow_mut(|c| { c.retain(|x| x.upgrade().is_some()); let old = c.iter().any(|x| x.upgrade().as_ref() == Some(&ctx)); if !old { c.push(ctx.downgrade()) } old }) { return }
    let proxy = proxy.clone();
    ctx.connect_download_started(move |_, d| {
        let tab = d.web_view().and_then(|w| SEEN.with_borrow(|s| s.iter().find(|x| x.0.upgrade().as_ref() == Some(&w)).map(|x| x.1))).unwrap_or(0);
        let to = std::rc::Rc::new(std::cell::RefCell::new((String::new(), None::<std::path::PathBuf>, true)));
        let (p, t) = (proxy.clone(), to.clone());
        d.connect_created_destination(move |d, to| {
            let url = d.request().and_then(|r| r.uri()).map(String::from).unwrap_or_default();
            let path = glib::filename_from_uri(to).map_or_else(|_| to.into(), |x| x.0);
            *t.borrow_mut() = (url.clone(), Some(path.clone()), true);
            let _ = p.send_event(Msg::Download(tab, url, path));
        });
        let t = to.clone();
        d.connect_failed(move |_, _| t.borrow_mut().2 = false);
        let p = proxy.clone();
        d.connect_finished(move |_| { let (url, path, ok) = to.borrow().clone(); if path.is_some() { let _ = p.send_event(Msg::Downloaded(url, path, ok)); } });
    });
}
pub fn tab(v: &WebView, id: u32, proxy: Proxy, _: Option<&WebView>) {
    SEEN.with_borrow_mut(|s| { s.retain(|x| x.0.upgrade().is_some()); s.push((v.webview().downgrade(), id)) });
    downloads(&v.webview(), &proxy);
    // What the page cannot show, and what the site wants saved, is a download.
    v.webview().connect_decide_policy(|_, d, kind| {
        let Some(r) = d.dynamic_cast_ref::<webkit2gtk::ResponsePolicyDecision>() else { return false };
        if kind != webkit2gtk::PolicyDecisionType::Response { return false }
        let saved = r.response().and_then(|x| x.http_headers()).and_then(|h| h.one("Content-Disposition")).is_some_and(|v| v.trim_start().to_ascii_lowercase().starts_with("attachment"));
        if saved || !r.is_mime_type_supported() { d.download(); true } else { false }
    });
    let p = proxy.clone();
    v.webview().connect_load_failed(move |_, _, uri, e| {
        // Cancelled by a newer load, or turned into a download.
        if e.matches(NetworkError::Cancelled) || e.matches(webkit2gtk::PolicyError::FrameLoadInterruptedByPolicyChange) { return false }
        let _ = p.send_event(Msg::Failed(id, uri.into(), e.message().into()));
        true
    });
    v.webview().connect_load_failed_with_tls_errors(move |_, uri, _, _| { let _ = proxy.send_event(Msg::Failed(id, uri.into(), "The site's certificate is not valid, so the connection is not safe".into())); true });
}
pub fn forget(_: &WebView) {}
pub fn shot(v: &WebView, done: Shot) {
    let w = v.webview();
    // Cairo writes the PNG itself: newer systems start a sandboxed helper for every picture gdk-pixbuf saves, and that can fail.
    w.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, gio::Cancellable::NONE, move |r| {
        let mut b = vec![];
        done(r.map_err(|e| e.to_string()).and_then(|s| cairo::ImageSurface::try_from(s).map_err(|_| "no picture".to_string())).and_then(|s| s.write_to_png(&mut b).map_err(|e| e.to_string())).map(|_| (b, "image/png")))
    });
}
pub fn system(what: &str, reveal: bool) {
    let p = Path::new(what);
    let u = if p.is_absolute() { glib::filename_to_uri(if reveal { p.parent().unwrap_or(p) } else { p }, None).map(|s| s.to_string()).unwrap_or_default() } else { what.into() };
    let _ = gio::AppInfo::launch_default_for_uri(&u, gio::AppLaunchContext::NONE);
}
pub fn install(_: &muda::Menu) {}
pub fn popup(m: &muda::Menu, w: &Window) { let s = w.inner_size().to_logical::<f64>(w.scale_factor()); m.show_context_menu_for_gtk_window(w.gtk_window().upcast_ref(), Some(muda::dpi::LogicalPosition::new(s.width - 270.0, 82.0).into())); }
