use dino::Msg;
use muda::ContextMenu;
use std::{path::Path, sync::atomic::Ordering::Relaxed};
use tao::{event_loop::EventLoopProxy, platform::windows::{IconExtWindows, WindowExtWindows}, window::{Icon, Window}};
use webview2_com::{CapturePreviewCompletedHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler, PermissionRequestedEventHandler, take_pwstr, Microsoft::Web::WebView2::Win32::*};
use windows::{Win32::{System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET}, UI::{Shell::{SHCreateMemStream, ShellExecuteW}, WindowsAndMessaging::{HWND_TOP, SW_SHOWNORMAL, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos}}}, core::{HSTRING, PWSTR, w}};
use wry::{WebView, WebViewBuilder, WebViewBuilderExtWindows, WebViewExtWindows};

type Proxy = EventLoopProxy<Msg>;
type Shot = Box<dyn Fn(Result<(Vec<u8>, &'static str), String>)>;

pub fn icon() -> Option<Icon> { Icon::from_resource(1, None).ok() }
pub fn common<'a>(b: WebViewBuilder<'a>, _: &Path) -> WebViewBuilder<'a> { b.with_browser_accelerator_keys(false).with_general_autofill_enabled(true) }
pub fn prepare(_: &WebView, _: Proxy) {}
pub fn tab(v: &WebView, id: u32, proxy: Proxy, bar: Option<&WebView>) {
    unsafe {
        // The bar stays above the page: its suggestions open over it.
        if let Some(b) = bar { let _ = SetWindowPos(b.hwnd(), Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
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
