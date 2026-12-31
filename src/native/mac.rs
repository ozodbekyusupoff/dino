use block2::{Block, RcBlock};
use dino::Msg;
use objc2::{MainThreadMarker, MainThreadOnly, class, ffi, msg_send, rc::Retained, runtime::{AnyClass, AnyObject, Bool, Imp, Sel}, sel};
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
pub fn prepare(bar: &WebView, proxy: Proxy, _: &Path) {
    full_speed(bar);
    let p = proxy.clone();
    let done = RcBlock::new(move |list: *mut AnyObject, _: *mut NSError| { LIST.set(unsafe { Retained::retain(list) }); let _ = p.send_event(Msg::Command("_shield".into())); });
    unsafe {
        let store: *mut AnyObject = msg_send![class!(WKContentRuleListStore), defaultStore];
        let _: () = msg_send![store, compileContentRuleListForIdentifier: ns_string!("dino"), encodedContentRuleList: &*NSString::from_str(&dino::shield::rules()), completionHandler: &*done];
    }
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
thread_local! { static LIST: std::cell::Cell<Option<Retained<AnyObject>>> = const { std::cell::Cell::new(None) }; }
pub fn shield(v: &WebView, _: u32, on: bool) {
    let list = LIST.take();
    unsafe {
        let c: Retained<AnyObject> = msg_send![&*v.webview().configuration(), userContentController];
        let _: () = msg_send![&*c, removeAllContentRuleLists];
        if on && let Some(l) = &list { let _: () = msg_send![&*c, addContentRuleList: &**l]; }
    }
    LIST.set(list);
}
/// WebKit holds pages near 60 frames a second unless this switch is off. Safari has it under Feature Flags; there is no public call,
/// so each step is asked for first, and a system without it simply stays at 60.
fn full_speed(v: &WebView) {
    unsafe {
        let p = v.webview().configuration().preferences();
        let (list, set) = (sel!(_features), sel!(_setEnabled:forFeature:));
        let has: bool = msg_send![class!(WKPreferences), respondsToSelector: list];
        let can: bool = msg_send![&*p, respondsToSelector: set];
        if !has || !can { return }
        let all: Retained<NSArray<AnyObject>> = msg_send![class!(WKPreferences), _features];
        for f in all.iter() {
            let named: bool = msg_send![&*f, respondsToSelector: sel!(key)];
            if !named { return }
            let key: Retained<NSString> = msg_send![&*f, key];
            if key.to_string() == "PreferPageRenderingUpdatesNear60FPSEnabled" { let _: () = msg_send![&*p, _setEnabled: false, forFeature: &*f]; }
        }
    }
}
/// The bar stays above everything: its suggestions open over the page.
pub fn under(v: &WebView, bar: Option<&WebView>) {
    let w = v.webview();
    full_speed(v);
    if let (Some(b), Some(p)) = (bar, unsafe { w.superview() }) { let b = b.webview(); let (w, b): (&NSView, &NSView) = (&w, &b); p.addSubview_positioned_relativeTo(w, NSWindowOrderingMode::Below, Some(b)) }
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

pub fn tab(v: &WebView, id: u32, _: Proxy) {
    let w = v.webview();
    if let Some(t) = &mut *TABS.lock().unwrap() { t.0.insert(Retained::as_ptr(&w) as usize, id); }
    unsafe {
        let _: () = msg_send![&*w.configuration().preferences(), setElementFullscreenEnabled: true];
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
#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" { fn IOPSCopyPowerSourcesInfo() -> *mut AnyObject; fn IOPSCopyPowerSourcesList(i: *mut AnyObject) -> *mut NSArray<AnyObject>; fn IOPSGetPowerSourceDescription(i: *mut AnyObject, s: *const AnyObject) -> *mut NSDictionary<NSString, AnyObject>; }
/// The processor's busy and idle ticks at the last look.
static TICKS: Mutex<(u32, u32)> = Mutex::new((0, 0));
pub fn sys() -> serde_json::Value {
    let ask = |k: &std::ffi::CStr, b: &mut [u8]| { let mut n = b.len(); unsafe { libc::sysctlbyname(k.as_ptr(), b.as_mut_ptr() as _, &mut n, ptr::null_mut(), 0) == 0 }.then_some(n) };
    let (mut chip, mut all) = ([0u8; 128], [0u8; 8]);
    let n = ask(c"machdep.cpu.brand_string", &mut chip).unwrap_or(0);
    ask(c"hw.memsize", &mut all);
    let (v, p) = (NSProcessInfo::processInfo().operatingSystemVersion(), NSProcessInfo::processInfo().processorCount());
    let mut out = serde_json::json!({ "os": format!("macOS {}.{}", v.majorVersion, v.minorVersion), "chip": String::from_utf8_lossy(&chip[..n.saturating_sub(1)]), "cores": p });
    unsafe {
        #[allow(deprecated)]
        let host = libc::mach_host_self();
        let mut m: libc::vm_statistics64 = std::mem::zeroed();
        let mut k = (size_of_val(&m) / 4) as u32;
        // What Activity Monitor calls used: programs' own pages, the system's fixed ones and the compressed.
        if libc::host_statistics64(host, libc::HOST_VM_INFO64, &mut m as *mut _ as _, &mut k) == 0 { out["memory"] = serde_json::json!([(m.internal_page_count.saturating_sub(m.purgeable_count) + m.wire_count + m.compressor_page_count) as u64 * libc::sysconf(libc::_SC_PAGESIZE) as u64, u64::from_ne_bytes(all)]) }
        let mut c: libc::host_cpu_load_info = std::mem::zeroed();
        let mut k = (size_of_val(&c) / 4) as u32;
        if libc::host_statistics64(host, libc::HOST_CPU_LOAD_INFO, &mut c as *mut _ as _, &mut k) == 0 {
            let t = c.cpu_ticks;
            out["cpu"] = crate::desktop::busy(&TICKS, t[0].wrapping_add(t[1]).wrapping_add(t[3]), t[2]);
        }
        let mut d: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c"/System/Volumes/Data".as_ptr(), &mut d) == 0 { out["disk"] = serde_json::json!([d.f_bavail as u64 * d.f_frsize as u64, d.f_blocks as u64 * d.f_frsize as u64]) }
        if let Some(info) = Retained::from_raw(IOPSCopyPowerSourcesInfo()) && let Some(l) = Retained::from_raw(IOPSCopyPowerSourcesList(Retained::as_ptr(&info) as _)) {
            for s in l.iter() {
                let Some(d) = IOPSGetPowerSourceDescription(Retained::as_ptr(&info) as _, &*s).as_ref() else { continue };
                let text = |k: &str| d.objectForKey(&NSString::from_str(k)).and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string());
                if text("Type").as_deref() != Some("InternalBattery") { continue }
                if let Some(n) = d.objectForKey(ns_string!("Current Capacity")).and_then(|o| o.downcast::<NSNumber>().ok()) { out["battery"] = n.as_i64().into(); out["charging"] = (text("Power Source State").as_deref() == Some("AC Power")).into() }
            }
        }
    }
    out
}
pub fn system(what: &str, reveal: bool) {
    let ws = NSWorkspace::sharedWorkspace();
    let file = Path::new(what).is_absolute();
    let u = if file { Some(NSURL::fileURLWithPath(&NSString::from_str(what))) } else { NSURL::URLWithString(&NSString::from_str(what)) };
    let Some(u) = u else { return };
    if reveal { ws.activateFileViewerSelectingURLs(&NSArray::from_slice(&[&*u])) } else { ws.openURL(&u); }
}
pub fn pick(m: &muda::Menu, w: &Window) { use muda::ContextMenu; unsafe { m.show_context_menu_for_nsview(w.ns_view() as _, None); } }
pub fn install(m: &muda::Menu) { m.init_for_nsapp() }
pub fn popup(m: &muda::Menu, w: &Window) {
    use muda::ContextMenu;
    let s = w.inner_size().to_logical::<f64>(w.scale_factor());
    unsafe { m.show_context_menu_for_nsview(w.ns_view() as _, Some(muda::dpi::LogicalPosition::new(s.width - 250.0, 82.0).into())); }
}
