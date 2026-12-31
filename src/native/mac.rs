use block2::{Block, RcBlock};
use dino::Msg;
use objc2::{MainThreadMarker, MainThreadOnly, ffi, msg_send, rc::Retained, runtime::{AnyClass, AnyObject, Bool, Imp, Sel}, sel};
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSTextField, NSView, NSWindowOrderingMode, NSWorkspace};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSPoint, NSProcessInfo, NSRect, NSSize, NSString, NSURL, ns_string};
use objc2_web_kit::{WKFrameInfo, WKSnapshotConfiguration, WKWebView};
use std::{collections::HashMap, path::Path, ptr, sync::Mutex};
use tao::{event_loop::EventLoopProxy, platform::macos::WindowExtMacOS, window::Window};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtDarwin, WebViewExtMacOS};

type Proxy = EventLoopProxy<Msg>;
type Shot = Box<dyn Fn(Result<(Vec<u8>, &'static str), String>)>;
/// Which tab a web view belongs to, for the delegate methods added below.
static TABS: Mutex<Option<(HashMap<usize, u32>, Proxy)>> = Mutex::new(None);

pub fn common<'a>(b: WebViewBuilder<'a>, dir: &Path) -> WebViewBuilder<'a> {
    // Safari's own name for this system: the engine is the same, and sites pick working code by it.
    let v = NSProcessInfo::processInfo().operatingSystemVersion().majorVersion;
    let v = if v >= 26 { v } else { v + 3 };
    let b = b.with_user_agent(format!("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/{v}.0 Safari/605.1.15"));
    if std::env::var_os("DINO_HOME").is_none() { return b }
    // A separate profile folder gets separate cookies.
    use std::hash::{Hash, Hasher};
    let id = [1u8, 2].map(|n| { let mut h = std::hash::DefaultHasher::new(); (n, dir).hash(&mut h); h.finish().to_le_bytes() }).concat();
    b.with_data_store_identifier(id.try_into().unwrap())
}

/// wry leaves out page dialogs and failed loads on macOS. WebKit asks each delegate what it can do when a view is made,
/// so the methods are added to wry's delegate classes right after the first view exists.
pub fn prepare(bar: &WebView, proxy: Proxy) {
    *TABS.lock().unwrap() = Some((HashMap::new(), proxy));
    let v = bar.webview();
    unsafe {
        let ui: *mut AnyObject = msg_send![&*v, UIDelegate];
        let nav: *mut AnyObject = msg_send![&*v, navigationDelegate];
        let add = |o: *mut AnyObject, s: Sel, f: Imp, types: &std::ffi::CStr| { if !o.is_null() { ffi::class_addMethod(ffi::object_getClass(o) as *mut AnyClass, s, f, types.as_ptr()); } };
        add(ui, sel!(webView:runJavaScriptAlertPanelWithMessage:initiatedByFrame:completionHandler:), std::mem::transmute::<extern "C-unwind" fn(_, _, _, _, _, _), Imp>(alert), c"v@:@@@@?");
        add(ui, sel!(webView:runJavaScriptConfirmPanelWithMessage:initiatedByFrame:completionHandler:), std::mem::transmute::<extern "C-unwind" fn(_, _, _, _, _, _), Imp>(confirm), c"v@:@@@@?");
        add(ui, sel!(webView:runJavaScriptTextInputPanelWithPrompt:defaultText:initiatedByFrame:completionHandler:), std::mem::transmute::<extern "C-unwind" fn(_, _, _, _, _, _, _), Imp>(prompt), c"v@:@@@@@?");
        add(nav, sel!(webView:didFailProvisionalNavigation:withError:), std::mem::transmute::<extern "C-unwind" fn(_, _, _, _, _), Imp>(failed), c"v@:@@@");
    }
}
fn ask(frame: *mut WKFrameInfo, text: *mut NSString, input: Option<*mut NSString>, cancel: bool) -> Option<String> {
    let mtm = MainThreadMarker::new()?;
    let a = NSAlert::new(mtm);
    unsafe {
        if let Some(f) = frame.as_ref() { a.setMessageText(&f.securityOrigin().host()) }
        if let Some(t) = text.as_ref() { a.setInformativeText(t) }
        a.addButtonWithTitle(ns_string!("OK"));
        if cancel { a.addButtonWithTitle(ns_string!("Cancel")); }
        let field = input.map(|d| { let f = NSTextField::initWithFrame(NSTextField::alloc(mtm), NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(280.0, 24.0))); if let Some(d) = d.as_ref() { f.setStringValue(d) } a.setAccessoryView(Some(&f)); a.window().setInitialFirstResponder(Some(&f)); f });
        (a.runModal() == NSAlertFirstButtonReturn).then(|| field.map_or(String::new(), |f| f.stringValue().to_string()))
    }
}
extern "C-unwind" fn alert(_: *mut AnyObject, _: Sel, _: *mut WKWebView, text: *mut NSString, frame: *mut WKFrameInfo, done: *mut Block<dyn Fn()>) { ask(frame, text, None, false); unsafe { (*done).call(()) } }
extern "C-unwind" fn confirm(_: *mut AnyObject, _: Sel, _: *mut WKWebView, text: *mut NSString, frame: *mut WKFrameInfo, done: *mut Block<dyn Fn(Bool)>) { let r = ask(frame, text, None, true).is_some(); unsafe { (*done).call((Bool::new(r),)) } }
extern "C-unwind" fn prompt(_: *mut AnyObject, _: Sel, _: *mut WKWebView, text: *mut NSString, value: *mut NSString, frame: *mut WKFrameInfo, done: *mut Block<dyn Fn(*mut NSString)>) {
    let r = ask(frame, text, Some(value), true).map(|s| NSString::from_str(&s));
    unsafe { (*done).call((r.as_ref().map_or(ptr::null_mut(), |s| Retained::as_ptr(s) as *mut NSString),)) }
}
extern "C-unwind" fn failed(_: *mut AnyObject, _: Sel, view: *mut WKWebView, _: *mut AnyObject, error: *mut NSError) {
    let Some(e) = (unsafe { error.as_ref() }) else { return };
    // Cancelled by a newer load, or turned into a download.
    if e.code() == -999 || e.code() == 102 || e.code() == 204 { return }
    let url = e.userInfo().objectForKey(ns_string!("NSErrorFailingURLStringKey")).and_then(|o| o.downcast::<NSString>().ok()).map_or(String::new(), |s| s.to_string());
    if let Some((tabs, proxy)) = &*TABS.lock().unwrap() && let Some(id) = tabs.get(&(view as usize)) { let _ = proxy.send_event(Msg::Failed(*id, url, e.localizedDescription().to_string())); }
}

pub fn tab(v: &WebView, id: u32, _: Proxy, bar: Option<&WebView>) {
    let w = v.webview();
    if let Some(t) = &mut *TABS.lock().unwrap() { t.0.insert(Retained::as_ptr(&w) as usize, id); }
    unsafe {
        let _: () = msg_send![&*w.configuration().preferences(), setElementFullscreenEnabled: true];
        // The bar stays above the page: its suggestions open over it.
        if let (Some(b), Some(p)) = (bar, w.superview()) { let b = b.webview(); let (w, b): (&NSView, &NSView) = (&w, &b); p.addSubview_positioned_relativeTo(w, NSWindowOrderingMode::Below, Some(b)) }
    }
}
pub fn forget(v: &WebView) { let w = v.webview(); if let Some(t) = &mut *TABS.lock().unwrap() { t.0.remove(&(Retained::as_ptr(&w) as usize)); } }

pub fn shot(v: &WebView, done: Shot) {
    let w = v.webview();
    let c = unsafe { WKSnapshotConfiguration::new(MainThreadMarker::new().unwrap()) };
    // Half of a retina picture: enough to read, a quarter of the size.
    unsafe { c.setSnapshotWidth(Some(&NSNumber::new_f64((w.frame().size.width / 2.0).clamp(400.0, 640.0)))) };
    let h = RcBlock::new(move |img: *mut NSImage, err: *mut NSError| {
        let r = unsafe { img.as_ref() }.and_then(|i| i.TIFFRepresentation()).and_then(|t| NSBitmapImageRep::imageRepWithData(&t)).and_then(|b| unsafe { b.representationUsingType_properties(NSBitmapImageFileType::JPEG, &NSDictionary::new()) });
        done(r.map(|d| (d.to_vec(), "image/jpeg")).ok_or_else(|| unsafe { err.as_ref() }.map_or("no picture".into(), |e| e.localizedDescription().to_string())));
    });
    unsafe { w.takeSnapshotWithConfiguration_completionHandler(Some(&c), &h) };
}
pub fn system(what: &str, reveal: bool) {
    let ws = NSWorkspace::sharedWorkspace();
    let file = Path::new(what).is_absolute();
    let u = if file { Some(NSURL::fileURLWithPath(&NSString::from_str(what))) } else { NSURL::URLWithString(&NSString::from_str(what)) };
    let Some(u) = u else { return };
    if reveal { ws.activateFileViewerSelectingURLs(&NSArray::from_slice(&[&*u])) } else { ws.openURL(&u); }
}
pub fn install(m: &muda::Menu) { m.init_for_nsapp() }
pub fn popup(m: &muda::Menu, w: &Window) {
    use muda::ContextMenu;
    let s = w.inner_size().to_logical::<f64>(w.scale_factor());
    unsafe { m.show_context_menu_for_nsview(w.ns_view() as _, Some(muda::dpi::LogicalPosition::new(s.width - 250.0, 82.0).into())); }
}
