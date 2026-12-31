use dino::Msg;
use gtk::{gdk, gio, glib, prelude::*};
use muda::ContextMenu;
use std::{collections::HashMap, path::Path};
use tao::{event_loop::EventLoopProxy, platform::unix::WindowExtUnix, window::{Icon, Window}};
use webkit2gtk::{NetworkError, SnapshotOptions, SnapshotRegion, WebViewExt};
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
pub fn common<'a>(b: WebViewBuilder<'a>, _: &Path) -> WebViewBuilder<'a> { b }
pub fn prepare(_: &WebView, _: Proxy) {}
pub fn tab(v: &WebView, id: u32, proxy: Proxy, _: Option<&WebView>) {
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
    let (x, y) = (w.allocated_width(), w.allocated_height());
    w.snapshot(SnapshotRegion::Visible, SnapshotOptions::NONE, gio::Cancellable::NONE, move |r| {
        done(r.map_err(|e| e.to_string()).and_then(|s| gdk::pixbuf_get_from_surface(&s, 0, 0, x, y).ok_or("no picture".to_string())).and_then(|p| p.save_to_bufferv("jpeg", &[("quality", "80")]).map_err(|e| e.to_string())).map(|b| (b.to_vec(), "image/jpeg")))
    });
}
pub fn system(what: &str, reveal: bool) {
    let p = Path::new(what);
    let u = if p.is_absolute() { glib::filename_to_uri(if reveal { p.parent().unwrap_or(p) } else { p }, None).map(|s| s.to_string()).unwrap_or_default() } else { what.into() };
    let _ = gio::AppInfo::launch_default_for_uri(&u, gio::AppLaunchContext::NONE);
}
pub fn install(_: &muda::Menu) {}
pub fn popup(m: &muda::Menu, w: &Window) { let s = w.inner_size().to_logical::<f64>(w.scale_factor()); m.show_context_menu_for_gtk_window(w.gtk_window().upcast_ref(), Some(muda::dpi::LogicalPosition::new(s.width - 270.0, 82.0).into())); }
