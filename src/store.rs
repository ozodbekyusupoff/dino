//! Everything Dino remembers, in one JSON file in the profile folder.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Page {
    pub url: String, pub title: String, pub time: u64, pub count: u32,
    /// Only open tabs have these.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
    #[serde(skip_serializing_if = "none")]
    pub group: u32,
}
fn none(n: &u32) -> bool { *n == 0 }

/// Tabs that belong together. A shut group shows only its name.
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Group { pub id: u32, pub name: String, pub color: u32, pub shut: bool }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Download { pub url: String, pub path: String, pub time: u64, pub state: String, #[serde(skip)] pub private: bool }
/// Downloads of private tabs are never written to the file.
fn open_only<S: serde::Serializer>(l: &[Download], s: S) -> Result<S::Ok, S::Error> { s.collect_seq(l.iter().filter(|d| !d.private)) }

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Flow { pub steps: Vec<Value>, pub time: u64, pub runs: u32 }

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Settings { pub search: String, pub lang: String, pub home: String, pub restore: bool, pub sleep: bool, pub ai: bool, pub theme: String, pub color: String, pub vertical: bool, pub shield: bool, pub updates: bool }
impl Default for Settings {
    fn default() -> Self { Self { search: "google".into(), lang: String::new(), home: String::new(), restore: true, sleep: true, ai: true, theme: String::new(), color: String::new(), vertical: false, shield: true, updates: true } }
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Data {
    pub settings: Settings,
    pub history: Vec<Page>,
    pub bookmarks: Vec<Page>,
    #[serde(serialize_with = "open_only")] pub downloads: Vec<Download>,
    pub flows: BTreeMap<String, Flow>,
    /// Open tabs: address and title, and which one was in front.
    pub session: Vec<Page>,
    pub front: usize,
    pub groups: Vec<Group>,
    /// Sites the person lets show ads.
    pub open: Vec<String>,
    /// When Dino last asked whether there is a newer version.
    pub asked: u64,
    /// Site icons for the start page: host to address.
    pub icons: BTreeMap<String, String>,
    #[serde(skip)]
    pub dirty: bool,
    #[serde(skip)]
    dir: PathBuf,
}

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// Replaces a file in one step, so a crash never leaves half of it. Only the owner can read it.
pub fn write_private(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_extension("tmp");
    let mut o = fs::OpenOptions::new();
    o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    io::Write::write_all(&mut o.open(&tmp)?, text.as_bytes())?;
    fs::rename(tmp, path)
}

impl Data {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join("dino.json");
        let mut d: Data = match fs::read_to_string(&file) {
            // A file that cannot be read is kept aside, never overwritten.
            Ok(s) => serde_json::from_str(&s).unwrap_or_else(|_| { let _ = fs::rename(&file, dir.join(format!("dino-broken-{}.json", now()))); Data::default() }),
            Err(_) => Data::default(),
        };
        d.dir = dir.into();
        d
    }
    pub fn save(&mut self) {
        if !self.dirty { return }
        if let Ok(s) = serde_json::to_string(self) {
            if write_private(&self.dir.join("dino.json"), &s).is_ok() { self.dirty = false }
        }
    }
    // shortcut: the whole file is written again on every save, move to SQLite if history grows past 5000 pages.
    pub fn visit(&mut self, url: &str, title: &str) {
        let count = match self.history.iter().position(|p| p.url == url) { Some(i) => self.history.remove(i).count, None => 0 };
        self.history.push(Page { url: url.into(), title: title.into(), time: now(), count: count + 1, ..Default::default() });
        if self.history.len() > 5000 { self.history.remove(0); }
        self.dirty = true;
    }
    pub fn rename(&mut self, url: &str, title: &str) {
        if let Some(p) = self.history.iter_mut().rev().take(20).find(|p| p.url == url) { p.title = title.into(); self.dirty = true }
    }
    pub fn suggest(&self, text: &str) -> Vec<Value> {
        let words: Vec<String> = text.to_lowercase().split_whitespace().map(Into::into).collect();
        if words.is_empty() { return vec![] }
        let hit = |p: &&Page| { let s = format!("{} {}", p.url, p.title).to_lowercase(); words.iter().all(|w| s.contains(w)) };
        let mut list: Vec<(u64, bool, &Page)> = self.bookmarks.iter().filter(hit).map(|p| (1_000_000, true, p)).collect();
        for p in self.history.iter().filter(hit) {
            if list.iter().any(|x| x.2.url == p.url) { continue }
            let host = p.url.split("//").nth(1).unwrap_or("").trim_start_matches("www.");
            list.push((p.count as u64 * 10 + if host.starts_with(&words[0]) { 5000 } else { 0 } + if host.trim_end_matches('/').contains('/') { 0 } else { 200 }, false, p));
        }
        list.sort_by_key(|x| std::cmp::Reverse((x.0, x.2.time)));
        list.iter().take(6).map(|(_, b, p)| serde_json::json!({ "url": p.url, "title": p.title, "saved": b })).collect()
    }
}

/// What the person typed: an address, or words to search for.
pub fn resolve(text: &str, search: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty() { return None }
    if let Some(p) = t.strip_prefix("dino://") { return Some(crate::internal(p)) }
    let low = t.to_lowercase();
    if ["http://", "https://", "file://", "about:", "data:"].iter().any(|s| low.starts_with(s)) { return url::Url::parse(t).ok().map(|u| u.to_string()) }
    let host = t.split(['/', '?', '#']).next().unwrap_or("");
    let name = host.rsplit_once(':').filter(|(_, p)| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())).map_or(host, |x| x.0);
    let local = name == "localhost" || name.ends_with(".localhost") || name.parse::<std::net::Ipv4Addr>().is_ok() || (name.starts_with('[') && name.ends_with(']'));
    let tld = name.rsplit('.').next().unwrap_or("");
    let site = name.contains('.') && !t.contains(' ') && tld.chars().count() > 1 && tld.chars().all(char::is_alphabetic) || name.contains(".xn--");
    if !t.contains(' ') && (local || site) { return url::Url::parse(&format!("{}://{t}", if local { "http" } else { "https" })).ok().map(|u| u.to_string()) }
    let base = match search { "duckduckgo" => "https://duckduckgo.com/?q=", "bing" => "https://www.bing.com/search?q=", "yandex" => "https://yandex.com/search/?text=", _ => "https://www.google.com/search?q=" };
    Some(format!("{base}{}", url::form_urlencoded::byte_serialize(t.as_bytes()).collect::<String>()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn typed_text_becomes_an_address() {
        let r = |t| resolve(t, "google").unwrap_or_default();
        assert_eq!(r("example.com"), "https://example.com/");
        assert_eq!(r("localhost:3000/a"), "http://localhost:3000/a");
        assert_eq!(r("192.168.1.1"), "http://192.168.1.1/");
        assert_eq!(r("HTTP://a.uz/x"), "http://a.uz/x");
        assert_eq!(r("rust 1.5"), "https://www.google.com/search?q=rust+1.5");
        assert_eq!(r("3.14"), "https://www.google.com/search?q=3.14");
        assert_eq!(r("javascript:alert(1)"), "https://www.google.com/search?q=javascript%3Aalert%281%29");
        assert_eq!(resolve("  ", "google"), None);
    }
    #[test]
    fn broken_file_is_kept_aside() {
        let d = std::env::temp_dir().join(format!("dino-test-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("dino.json"), "{oops").unwrap();
        let mut x = Data::load(&d);
        x.visit("https://a.uz/", "A");
        x.visit("https://a.uz/", "A");
        x.save();
        assert_eq!(fs::read_dir(&d).unwrap().count(), 2);
        let y = Data::load(&d);
        assert_eq!((y.history.len(), y.history[0].count), (1, 2));
        fs::remove_dir_all(d).unwrap();
    }
}
