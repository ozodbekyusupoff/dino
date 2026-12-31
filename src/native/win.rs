use dino::Msg;
use muda::ContextMenu;
use std::{path::Path, sync::atomic::Ordering::Relaxed};
use tao::{event_loop::EventLoopProxy, platform::windows::{IconExtWindows, WindowExtWindows}, window::{Icon, Window}};
use webview2_com::{CapturePreviewCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, PermissionRequestedEventHandler, WebResourceRequestedEventHandler, take_pwstr, Microsoft::Web::WebView2::Win32::*};
use windows::{Win32::{System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET}, UI::{Shell::{SHCreateMemStream, ShellExecuteW}, WindowsAndMessaging::{HWND_TOP, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos}}}, core::{HSTRING, Interface, PWSTR, w}};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

type Proxy = EventLoopProxy<Msg>;
type Shot = Box<dyn Fn(Result<(Vec<u8>, &'static str), String>)>;

pub fn icon() -> Option<Icon> { Icon::from_resource(1, None).ok() }
pub fn common<'a>(b: WebViewBuilder<'a>, _: &Path) -> WebViewBuilder<'a> { b.with_browser_accelerator_keys(false).with_general_autofill_enabled(true) }
pub fn prepare(_: &WebView, _: Proxy, _: &Path) {}
thread_local! { static ON: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default(); }
pub fn shield(_: &WebView, id: u32, on: bool) { ON.with_borrow_mut(|s| if on { s.insert(id) } else { s.remove(&id) }); }
pub fn theme<'a>(l: impl Iterator<Item = &'a WebView>, t: Option<tao::window::Theme>) { for v in l { let _ = v.set_theme(match t { Some(tao::window::Theme::Dark) => wry::Theme::Dark, Some(_) => wry::Theme::Light, None => wry::Theme::Auto }); } }
/// The bar stays above everything: its suggestions open over the page.
pub fn under(_: &WebView, bar: Option<&WebView>) { if let Some(b) = bar { unsafe { let _ = SetWindowPos(b.hwnd(), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); } } }
/// Only requests that look like a listed host come here at all, so other traffic keeps its full speed.
unsafe fn guard(v: &WebView, id: u32) -> windows::core::Result<()> {
    unsafe {
        let (w, env) = (v.webview(), v.environment());
        let every = w.cast::<ICoreWebView2_22>().ok();
        for f in dino::shield::hosts().flat_map(|h| [format!("*://*{h}/*"), format!("*://*{h}:*")]) {
            let f = HSTRING::from(f);
            match &every { Some(e) => e.AddWebResourceRequestedFilterWithRequestSourceKinds(&f, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?, None => w.AddWebResourceRequestedFilter(&f, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)? }
        }
        // The page a person opens is never an ad, even on a listed host: only what other pages load from there is.
        let opening = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
        let mut token = Default::default();
        let o = opening.clone();
        w.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut url = PWSTR::null();
            args.Uri(&mut url)?;
            *o.borrow_mut() = take_pwstr(url).split('#').next().unwrap_or("").into();
            Ok(())
        })), &mut token)?;
        w.add_WebResourceRequested(&WebResourceRequestedEventHandler::create(Box::new(move |w, args| {
            let (Some(w), Some(args)) = (w, args) else { return Ok(()) };
            let (mut url, mut page) = (PWSTR::null(), PWSTR::null());
            args.Request()?.Uri(&mut url)?;
            w.Source(&mut page)?;
            let (url, page) = (take_pwstr(url), take_pwstr(page));
            let mut kind = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            args.ResourceContext(&mut kind)?;
            if kind == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT && url.split('#').next() == Some(opening.borrow().as_str()) { return Ok(()) }
            if ON.with_borrow(|s| s.contains(&id)) && dino::shield::blocks(&url, &page) { args.SetResponse(&env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?)?; }
            Ok(())
        })), &mut token)
    }
}
pub fn tab(v: &WebView, id: u32, proxy: Proxy) {
    unsafe {
        let _ = guard(v, id);
        let w = v.webview();
        if let Ok(s) = w.Settings() { let _ = s.SetIsBuiltInErrorPageEnabled(false); }
        let mut token = Default::default();
        // A second file in a row would stop at a question nobody sees while an AI works. Every file is listed under Downloads anyway.
        let _ = w.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
            args.PermissionKind(&mut kind)?;
            if kind == COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS { args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?; }
            Ok(())
        })), &mut token);
        // Which load an ending belongs to: a new view first opens about:blank, and our own load cuts that one off.
        let last = std::rc::Rc::new(std::cell::RefCell::new((0u64, String::new())));
        let newest = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let (l, new) = (last.clone(), newest.clone());
        let _ = w.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut n, mut url) = (0, PWSTR::null());
            args.NavigationId(&mut n)?;
            args.Uri(&mut url)?;
            new.store(n, Relaxed);
            *l.borrow_mut() = (n, take_pwstr(url));
            Ok(())
        })), &mut token);
        let _ = w.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut n = 0;
            args.NavigationId(&mut n)?;
            let (id_now, url) = last.borrow().clone();
            if n != id_now || url == "about:blank" { return Ok(()) }
            let mut ok = Default::default();
            args.IsSuccess(&mut ok)?;
            let mut why = COREWEBVIEW2_WEB_ERROR_STATUS::default();
            args.WebErrorStatus(&mut why)?;
            // An error page the site itself sent has status "unknown" and is shown as it is.
            if ok.as_bool() || why == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED || why == COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN { return Ok(()) }
            let text = match why {
                COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED => "The address was not found",
                COREWEBVIEW2_WEB_ERROR_STATUS_CANNOT_CONNECT | COREWEBVIEW2_WEB_ERROR_STATUS_SERVER_UNREACHABLE => "The server does not answer",
                COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => "No internet connection",
                COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "The server took too long",
                COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => "The site's certificate is not valid, so the connection is not safe",
                _ => "The connection was broken",
            };
            let m = Msg::Failed(id, url, text.into());
            // "Aborted" means a refused connection, but also a load that another one is about to replace: wait and see if one starts.
            if why == COREWEBVIEW2_WEB_ERROR_STATUS_CONNECTION_ABORTED {
                let (proxy, newest) = (proxy.clone(), newest.clone());
                std::thread::spawn(move || { std::thread::sleep(std::time::Duration::from_millis(150)); if newest.load(Relaxed) == n { let _ = proxy.send_event(m); } });
            } else { let _ = proxy.send_event(m); }
            Ok(())
        })), &mut token);
    }
}
pub fn forget(_: &WebView) {}
pub fn pick(m: &muda::Menu, w: &Window) { unsafe { m.show_context_menu_for_hwnd(w.hwnd() as _, None); } }
fn read(s: &IStream) -> windows::core::Result<Vec<u8>> {
    unsafe {
        let mut st = STATSTG::default();
        s.Stat(&mut st, STATFLAG_NONAME)?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        let mut b = vec![0u8; st.cbSize as usize];
        let mut n = 0;
        s.Read(b.as_mut_ptr() as _, b.len() as u32, Some(&mut n)).ok()?;
        b.truncate(n as usize);
        Ok(b)
    }
}
pub fn shot(v: &WebView, done: Shot) {
    unsafe {
        let Some(s) = SHCreateMemStream(None) else { return done(Err("out of memory".into())) };
        let done = std::rc::Rc::new(done);
        let (d, s2) = (done.clone(), s.clone());
        let h = CapturePreviewCompletedHandler::create(Box::new(move |r| { d(r.and_then(|_| read(&s2)).map(|b| (b, "image/jpeg")).map_err(|e| e.message())); Ok(()) }));
        if let Err(e) = v.webview().CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &s, &h) { done(Err(e.message())) }
    }
}
static TICKS: std::sync::Mutex<(u32, u32)> = std::sync::Mutex::new((0, 0));
pub fn sys() -> serde_json::Value {
    use windows::Win32::{Foundation::FILETIME, Storage::FileSystem::GetDiskFreeSpaceExW, System::{Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS}, Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW}, SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX}, Threading::GetSystemTimes}};
    let read = |k: &str, name: &str| unsafe {
        let mut b = [0u16; 128];
        let mut n = 256u32;
        RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(k), &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(b.as_mut_ptr() as _), Some(&mut n)).is_ok().then(|| String::from_utf16_lossy(&b[..(n as usize / 2).saturating_sub(1)]).trim().to_string())
    };
    let nt = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    // Windows 11 still calls itself 10 here; its builds start at 22000.
    let os = if read(nt, "CurrentBuild").and_then(|b| b.parse::<u32>().ok()).unwrap_or(0) >= 22000 { "Windows 11" } else { "Windows 10" };
    let mut out = serde_json::json!({ "os": os, "chip": read(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"), "cores": std::thread::available_parallelism().map_or(0, |n| n.get()) });
    unsafe {
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut m).is_ok() { out["memory"] = serde_json::json!([m.ullTotalPhys - m.ullAvailPhys, m.ullTotalPhys]) }
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        // Kernel time includes idle time. The low bits are dropped so the count fits.
        let n = |t: FILETIME| ((((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64) >> 14) as u32;
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() { out["cpu"] = crate::desktop::busy(&TICKS, n(kernel).wrapping_add(n(user)).wrapping_sub(n(idle)), n(idle)) }
        let (mut free, mut all) = (0u64, 0u64);
        if GetDiskFreeSpaceExW(None, Some(&mut free), Some(&mut all), None).is_ok() { out["disk"] = serde_json::json!([free, all]) }
        let mut p = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut p).is_ok() && p.BatteryLifePercent <= 100 && p.BatteryFlag & 128 == 0 { out["battery"] = p.BatteryLifePercent.into(); out["charging"] = (p.ACLineStatus == 1).into() }
    }
    out
}
pub fn system(what: &str, reveal: bool) {
    unsafe {
        if reveal { ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{what}\"")), None, SW_SHOWNORMAL); }
        else { ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL); }
    }
}
pub fn install(_: &muda::Menu) {}
pub fn popup(m: &muda::Menu, w: &Window) {
    let s = w.inner_size().to_logical::<f64>(w.scale_factor());
    unsafe { m.show_context_menu_for_hwnd(w.hwnd() as _, Some(muda::dpi::LogicalPosition::new(s.width - 270.0, 82.0).into())); }
}
