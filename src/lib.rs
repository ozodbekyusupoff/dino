//! Dino: one small core for every system. `Browser` holds the tabs and answers messages on the UI thread,
//! `Shell` is the thin native part (windows and web views), `mcp` lets an AI in.
pub mod browser;
pub mod mcp;
pub mod shield;
pub mod store;
#[cfg(target_os = "android")]
mod android;

pub use browser::{Browser, Msg, Nav, Shell};

/// Windows and Android cannot serve `dino://`, so there the built-in pages live on a host that never leaves the device.
#[cfg(any(windows, target_os = "android"))]
pub const HOME: &str = "http://dino.localhost/";
#[cfg(not(any(windows, target_os = "android")))]
pub const HOME: &str = "dino://localhost/";

pub fn internal(page: &str) -> String { format!("{HOME}{page}") }
pub fn is_internal(url: &str) -> bool { url.starts_with(HOME) }
/// The address as people see it.
pub fn shown(url: &str) -> String {
    match url.strip_prefix(HOME) { Some("newtab") => String::new(), Some(p) => format!("dino://{p}"), None if url == "about:blank" => String::new(), None => url.into() }
}

/// Built-in files: (type, content). Every page name shares one document.
pub fn asset(path: &str) -> (&'static str, &'static [u8]) {
    match path.trim_start_matches('/').split(['?', '#']).next().unwrap_or("") {
        "bar" => ("text/html; charset=utf-8", include_bytes!("../ui/bar.html")),
        "text.js" => ("text/javascript; charset=utf-8", include_bytes!("../ui/text.js")),
        "side" => ("text/html; charset=utf-8", include_bytes!("../ui/side.html")),
        "tabs.js" => ("text/javascript; charset=utf-8", include_bytes!("../ui/tabs.js")),
        "ai.js" => ("text/javascript; charset=utf-8", include_bytes!("../ui/ai.js")),
        "dino.css" => ("text/css; charset=utf-8", include_bytes!("../ui/dino.css")),
        "dino.svg" => ("image/svg+xml", include_bytes!("../ui/dino.svg")),
        _ => ("text/html; charset=utf-8", include_bytes!("../ui/pages.html")),
    }
}
pub const CSP: &str = "default-src 'none'; script-src 'unsafe-inline' 'self'; style-src 'unsafe-inline' 'self'; img-src 'self' data: http: https:; connect-src https://dinobrowser.web.app; frame-ancestors 'none'; base-uri 'none'; form-action 'none'";

pub fn random() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("the system has no random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}
pub fn encode(s: &str) -> String { url::form_urlencoded::byte_serialize(s.as_bytes()).collect() }

#[cfg(feature = "trace")]
pub fn trace(s: String) {
    use std::io::Write;
    let Some(p) = std::env::var_os("DINO_TRACE") else { return };
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() % 1_000_000);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) { let _ = writeln!(f, "{t} {}", s.chars().take(300).collect::<String>()); }
}
