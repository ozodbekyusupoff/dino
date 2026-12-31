use crate::{HOME, encode, internal, is_internal, random, shown, store::{self, Data, Download, Flow, Page}};
use serde_json::{Value, json};
use std::{collections::HashMap, path::PathBuf, sync::mpsc::Sender, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nav { Back, Forward, Reload, Stop }

/// What each system has to provide. Everything runs on the UI thread.
pub trait Shell {
    /// Makes the web view of a tab. `agent` must run in every document and frame before the page's scripts.
    fn open(&mut self, tab: u32, url: &str, private: bool, agent: &str);
    fn close(&mut self, tab: u32);
    /// Shows one tab. Tabs in `awake` stay alive out of sight, all others are hidden.
    fn front(&mut self, tab: u32, awake: &[u32]);
    fn load(&mut self, tab: u32, url: &str);
    fn nav(&mut self, tab: u32, nav: Nav);
    fn can(&self, tab: u32) -> (bool, bool);
    fn url(&self, tab: u32) -> Option<String>;
    fn js(&self, tab: u32, code: &str);
    fn bar(&self, code: &str);
    /// Height of the bar in points; it may cover the page while suggestions are open.
    fn grow(&mut self, height: u32);
    fn focus(&self, bar: bool);
    fn zoom(&self, tab: u32, scale: f64);
    fn print(&self, tab: u32);
    fn devtools(&self, tab: u32);
    /// Answers later with `Msg::Shot`.
    fn shot(&self, tab: u32, id: u64);
    fn title(&self, text: &str);
    fn menu(&self, labels: &dyn Fn(&str) -> String, popup: bool);
    fn clear(&self);
    /// Opens a file or an address of another app with the system.
    fn system(&self, what: &str, reveal: bool);
    fn drag(&self) {}
    fn quit(&mut self);
}

#[cfg_attr(feature = "trace", derive(Debug))]
pub enum Msg {
    /// From the bar, which only shows Dino's own document.
    Bar(String),
    /// From a page: tab, text, address of the frame that sent it.
    Page(u32, String, String),
    Started(u32, String),
    Finished(u32),
    Title(u32, String),
    Failed(u32, String, String),
    /// The web view itself did not start.
    Broken(u32, String),
    NewTab(u32, String),
    /// The page wants another app: tab, address.
    Outside(u32, String),
    Download(u32, String, PathBuf),
    Downloaded(String, Option<PathBuf>, bool),
    Shot(u64, Result<(Vec<u8>, &'static str), String>),
    Command(String),
    Ask(Ask, Sender<Ev>),
    External(String),
    Tick,
    Save,
}
#[cfg_attr(feature = "trace", derive(Debug))]
pub enum Ask { Tab(Option<u32>), Tabs, New(String, bool), Close(u32), Front(u32), Load(u32, String), Nav(u32, Nav), Run(u32, u64, Value), Shot(u32, u64), Flows, Flow(String), SaveFlow(String, Vec<Value>), DropFlow(String) }
#[derive(Debug)]
pub enum Ev { Done(Value), Fail(String), Start(usize), Value(usize, Value), Step(usize), Gone }

pub struct Tab {
    pub id: u32, pub url: String, pub title: String, icon: String, loading: bool, private: bool, asleep: bool, playing_dead: bool,
    used: Instant, agent_at: Option<Instant>, zoom: f64, nonce: String, name: String, why: String, left: String,
}
impl Tab { fn robot(&self, secs: u64) -> bool { self.agent_at.is_some_and(|t| t.elapsed() < Duration::from_secs(secs)) } }

pub struct Browser<S: Shell> {
    pub shell: S, pub tabs: Vec<Tab>, pub front: u32, pub data: Data,
    closed: Vec<String>, next: u32, calls: HashMap<u64, (u32, Sender<Ev>)>, navs: Vec<(u32, Sender<Ev>, bool)>,
    paused: bool, rec: Option<(u32, Vec<Value>)>, lang: String, outside: Option<String>, changed: bool, os: &'static str, finding: String, ready: bool,
}

/// Shortcuts the page's agent and the bar pass on. On macOS the menu bar already does it.
#[cfg(target_os = "macos")]
pub const KEYS: &str = r#"{"ctrl+tab":"next","ctrl+shift+tab":"prev"}"#;
#[cfg(not(target_os = "macos"))]
pub const KEYS: &str = r#"{"ctrl+t":"new","ctrl+shift+n":"private","ctrl+w":"close","ctrl+shift+t":"reopen","ctrl+l":"focus","alt+d":"focus","f6":"focus","ctrl+r":"reload","f5":"reload","ctrl+f":"find","ctrl+d":"bookmark","ctrl+h":"history","ctrl+shift+o":"bookmarks","ctrl+j":"downloads","ctrl+p":"print","ctrl+shift+i":"devtools","f12":"devtools","ctrl+tab":"next","ctrl+shift+tab":"prev","alt+arrowleft":"back","alt+arrowright":"forward","ctrl+=":"zoomin","ctrl+shift++":"zoomin","ctrl+-":"zoomout","ctrl+0":"zoom0","ctrl+1":"tab1","ctrl+2":"tab2","ctrl+3":"tab3","ctrl+4":"tab4","ctrl+5":"tab5","ctrl+6":"tab6","ctrl+7":"tab7","ctrl+8":"tab8","ctrl+9":"tab9"}"#;

const TEXT: &str = include_str!("../ui/text.js");
fn text(lang: &str, key: &str) -> String {
    static T: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| serde_json::from_str(TEXT.trim().trim_start_matches("const TEXT =").trim_end_matches(';')).unwrap_or_default());
    t[lang][key].as_str().or(t["en"][key].as_str()).unwrap_or(key).into()
}

fn is_site(url: &str) -> bool { !is_internal(url) && url != "about:blank" }

impl<S: Shell> Browser<S> {
    pub fn new(shell: S, data: Data, os: &'static str) -> Self {
        Self { shell, tabs: vec![], front: 0, data, closed: vec![], next: 1, calls: HashMap::new(), navs: vec![], paused: false, rec: None, lang: "en".into(), outside: None, changed: true, os, finding: String::new(), ready: false }
    }
    /// Brings back the last session; its tabs load only when opened.
    pub fn start(&mut self, urls: &[String]) {
        if self.data.settings.restore {
            for p in std::mem::take(&mut self.data.session) { let id = self.add(p.url, false, true); self.tab(id).unwrap().title = p.title; }
            if let Some(t) = self.tabs.get(self.data.front.min(self.tabs.len().saturating_sub(1))) { let id = t.id; self.show(id) }
        }
        for u in urls { self.external(u) }
        if self.tabs.is_empty() { self.open_new(false) }
    }
    fn external(&mut self, u: &str) {
        let known = std::path::Path::new(u).canonicalize().ok().filter(|p| p.is_file()).and_then(|p| url::Url::from_file_path(p).ok()).map(|u| u.to_string());
        if let Some(u) = known.or_else(|| store::resolve(u, &self.data.settings.search)) { let id = self.add(u, false, false); self.show(id) }
    }
    fn tab(&mut self, id: u32) -> Option<&mut Tab> { self.tabs.iter_mut().find(|t| t.id == id) }
    fn add(&mut self, url: String, private: bool, asleep: bool) -> u32 {
        let id = self.next;
        self.next += 1;
        let at = self.tabs.iter().position(|t| t.id == self.front).map_or(self.tabs.len(), |i| if asleep { self.tabs.len() } else { i + 1 });
        self.tabs.insert(at, Tab { id, title: String::new(), icon: String::new(), loading: false, private, asleep: true, playing_dead: false, used: Instant::now(), agent_at: None, zoom: 1.0, nonce: random(), name: format!("_{}", &random()[..12]), why: String::new(), left: String::new(), url });
        if !asleep { self.wake(id) }
        self.changed = true;
        id
    }
    fn wake(&mut self, id: u32) {
        let Some(t) = self.tab(id) else { return };
        if !t.asleep { return }
        t.asleep = false;
        t.loading = true;
        // A second random key is for frames only, so a page that is framed never learns the first.
        let agent = include_str!("../ui/agent.js").replace("/*ARGS*/", &format!("\"{}\",\"{}\",\"{}\",{KEYS}", t.nonce, t.name, random()));
        let (url, private) = (t.url.clone(), t.private);
        self.shell.open(id, &url, private, &agent);
    }
    fn open_new(&mut self, private: bool) {
        let home = if private || self.data.settings.home.is_empty() { None } else { store::resolve(&self.data.settings.home, &self.data.settings.search) };
        let id = self.add(home.unwrap_or_else(|| internal("newtab")), private, false);
        self.show(id);
        self.shell.focus(true);
        self.shell.bar("focusUrl()");
    }
    fn show(&mut self, id: u32) {
        self.wake(id);
        let Some(t) = self.tab(id) else { return };
        t.used = Instant::now();
        let title = t.title.clone();
        if let Some(t) = self.tabs.iter_mut().find(|t| t.id == self.front) { t.used = Instant::now() }
        self.front = id;
        self.place();
        self.shell.title(&title);
        self.changed = true;
    }
    fn place(&mut self) {
        let awake: Vec<u32> = self.tabs.iter().filter(|t| t.id != self.front && !t.asleep && t.robot(60)).map(|t| t.id).collect();
        self.shell.front(self.front, &awake);
    }
    fn close(&mut self, id: u32) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let t = self.tabs.remove(i);
        if !t.asleep { self.shell.close(id) }
        if !t.private && !is_internal(&t.url) { self.closed.push(t.url) }
        self.gone(id, "the tab was closed");
        if self.rec.as_ref().is_some_and(|r| r.0 == id) { self.stop_rec() }
        self.changed = true;
        if self.tabs.is_empty() { return if self.os == "android" { self.open_new(false) } else { self.save(); self.shell.quit() } }
        if self.front == id { let n = self.tabs[i.min(self.tabs.len() - 1)].id; self.show(n) }
    }
    /// Tells everyone waiting on a tab that nothing will come.
    fn gone(&mut self, id: u32, why: &str) {
        self.calls.retain(|_, (t, tx)| *t != id || { let _ = tx.send(Ev::Fail(why.into())); false });
        self.navs.retain(|(t, tx, _)| *t != id || { let _ = tx.send(Ev::Fail(why.into())); false });
    }
    fn load(&mut self, id: u32, url: String) {
        let Some(t) = self.tab(id) else { return };
        let asleep = t.asleep;
        t.left = std::mem::replace(&mut t.url, url.clone());
        t.loading = true; t.playing_dead = false; t.icon.clear();
        if asleep { self.wake(id) } else { self.shell.load(id, &url) } // A sleeping tab wakes at the new address, not at the old one first.
        self.changed = true;
    }
    fn call(&self, t: &Tab, id: u64, op: &Value) { self.shell.js(t.id, &format!("window.{0}&&{0}({1:?},{id},{op})", t.name, t.nonce)) }
    fn save(&mut self) {
        let keep: Vec<&Tab> = self.tabs.iter().filter(|t| !t.private && t.url != internal("newtab")).collect();
        self.data.front = keep.iter().position(|t| t.id == self.front).unwrap_or(0);
        self.data.session = keep.iter().map(|t| Page { url: t.url.clone(), title: t.title.clone(), ..Default::default() }).collect();
        self.data.dirty = true;
        self.data.save();
    }
    fn toast(&self, key: &str, more: &str, action: &str, arg: &str) { self.shell.bar(&format!("toast({})", json!([text(&self.lang, key), more, action, arg]))) }
    fn stop_rec(&mut self) {
        let Some((tab, steps)) = self.rec.take() else { return };
        if let Some(t) = self.tabs.iter().find(|t| t.id == tab) { self.call(t, 0, &json!({ "op": "rec", "on": false })) }
        self.changed = true;
        if steps.len() < 2 { return self.toast("rec_empty", "", "", "") }
        let mut n = 1;
        let base = text(&self.lang, "flow");
        while self.data.flows.contains_key(&format!("{base} {n}")) { n += 1 }
        self.data.flows.insert(format!("{base} {n}"), Flow { steps, time: store::now(), runs: 0 });
        self.data.dirty = true;
        self.page("flows");
    }
    fn page(&mut self, name: &str) {
        let u = internal(name);
        match self.tabs.iter().find(|t| t.url == u).map(|t| t.id) {
            Some(id) => { self.show(id); self.shell.nav(id, Nav::Reload) }
            None if self.tabs.iter().any(|t| t.id == self.front && t.url == internal("newtab")) => self.load(self.front, u),
            None => { let id = self.add(u, false, false); self.show(id) }
        }
    }

    pub fn on(&mut self, m: Msg) {
        #[cfg(feature = "trace")]
        crate::trace(format!("{m:?}"));
        match m {
            Msg::Bar(s) => if let Ok(v) = serde_json::from_str::<Value>(&s) { self.command(v["cmd"].as_str().unwrap_or(""), &v) },
            Msg::Command(c) => self.command(&c, &Value::Null),
            Msg::External(u) => self.external(&u),
            Msg::Page(id, body, from) => if let Ok(v) = serde_json::from_str::<Value>(&body) { self.from_page(id, v, &from) },
            Msg::Started(id, url) => {
                let failed = url.starts_with(&internal("error?"));
                if let Some(t) = self.tab(id) {
                    if !failed && !url.is_empty() { t.icon.clear(); t.url = url; t.playing_dead = false }
                    t.loading = true;
                }
                self.changed = true;
            }
            Msg::Finished(id) => {
                let Some(t) = self.tab(id) else { return };
                t.loading = false;
                let (url, title, private, z) = (t.url.clone(), t.title.clone(), t.private, t.zoom);
                if z != 1.0 { self.shell.zoom(id, z) }
                if !private && url.starts_with("http") && !is_internal(&url) { self.data.visit(&url, &title) }
                self.changed = true;
            }
            Msg::Title(id, title) => {
                let Some(t) = self.tab(id) else { return };
                t.title = title.clone();
                let (url, private) = (t.url.clone(), t.private);
                if !private { self.data.rename(&url, &title) }
                if id == self.front { self.shell.title(&title) }
                self.changed = true;
            }
            Msg::Failed(id, url, why) => {
                if is_internal(&url) { return } // Our own pages do not fail; an error page about an error page would never end.
                let android = self.os == "android";
                // An address that turned into a file leaves the page where it was.
                if self.data.downloads.last().is_some_and(|d| d.url == url && store::now().saturating_sub(d.time) < 5) { if let Some(t) = self.tab(id) { t.loading = false; self.changed = true } return }
                let Some(t) = self.tab(id) else { return };
                if t.loading && url == t.left && url != t.url {
                    // News of the page before, after another was asked for. On Android its failure may have swallowed that load, so it is sent again.
                    let u = t.url.clone();
                    return if android { self.shell.load(id, &u) };
                }
                if !url.is_empty() { t.url = url }
                t.why = format!("cannot open {}: {why}", t.url);
                t.playing_dead = true;
                t.title = shown(&t.url);
                let page = internal(&format!("error?u={}&why={}", encode(&t.url), encode(&why)));
                self.shell.load(id, &page);
                self.changed = true;
            }
            Msg::Broken(id, why) => self.gone(id, &why),
            Msg::NewTab(from, url) => {
                let private = self.tab(from).is_some_and(|t| t.private);
                // A page must not reach Dino's own pages or local files through a link.
                if !(url.starts_with("http") || url.starts_with("blob:") || url.starts_with("about:")) || is_internal(&url) { return }
                let robot = self.tab(from).is_some_and(|t| t.robot(5));
                let id = self.add(url, private, false);
                if robot { self.tab(id).unwrap().agent_at = Some(Instant::now()); self.place() } else { self.show(id) }
            }
            Msg::Outside(id, url) => if id == self.front { self.outside = Some(url.clone()); self.toast("outside", url.split(':').next().unwrap_or(""), "outside", "") },
            Msg::Download(id, url, path) => {
                if let Some(t) = self.tabs.iter().find(|t| t.id == id) { self.call(t, 0, &json!({ "op": "stay" })) }
                self.toast("dl_start", &path.file_name().unwrap_or_default().to_string_lossy(), "", "");
                self.data.downloads.push(Download { url, path: path.to_string_lossy().into(), time: store::now(), state: "going".into() });
                if self.data.downloads.len() > 200 { self.data.downloads.remove(0); }
                self.data.dirty = true;
            }
            Msg::Downloaded(url, path, ok) => {
                let Some(d) = self.data.downloads.iter_mut().rev().find(|d| d.state == "going" && (d.url == url || path.as_ref().is_some_and(|p| p.to_string_lossy() == d.path))) else { return };
                d.state = if ok { "done" } else { "failed" }.into();
                if let Some(p) = path { d.path = p.to_string_lossy().into() }
                let (p, name) = (d.path.clone(), PathBuf::from(&d.path).file_name().unwrap_or_default().to_string_lossy().to_string());
                self.data.dirty = true;
                self.toast(if ok { "dl_done" } else { "dl_failed" }, &name, if ok { "reveal" } else { "" }, &p);
            }
            Msg::Shot(id, r) => if let Some((_, tx)) = self.calls.remove(&id) { let _ = tx.send(match r { Ok((b, kind)) => Ev::Done(json!({ "data": base64(&b), "mime": kind })), Err(e) => Ev::Fail(e) }); },
            Msg::Ask(a, tx) => self.ask(a, tx),
            Msg::Tick => {
                // Tabs nobody looked at for ten minutes are asked whether they can sleep.
                if self.data.settings.sleep {
                    for t in self.tabs.iter().filter(|t| t.id != self.front && !t.asleep && t.used.elapsed() > Duration::from_secs(600) && !t.robot(600) && t.url.starts_with("http")) { self.call(t, 0, &json!({ "op": "idle" })) }
                }
                if self.data.dirty { self.save() }
                self.changed |= self.tabs.iter().any(|t| t.agent_at.is_some());
                for t in &mut self.tabs { if t.agent_at.is_some_and(|a| a.elapsed() > Duration::from_secs(600)) { t.agent_at = None } }
            }
            Msg::Save => self.save(),
        }
        if self.changed { self.changed = false; self.state() }
    }

    fn state(&self) {
        let Some(f) = self.tabs.iter().find(|t| t.id == self.front) else { return };
        let (back, forward) = if f.asleep { (false, false) } else { self.shell.can(f.id) };
        let url = if f.playing_dead { f.url.clone() } else { shown(&f.url) };
        let tabs: Vec<Value> = self.tabs.iter().map(|t| json!({ "id": t.id, "title": t.title, "icon": t.icon, "loading": t.loading, "private": t.private, "asleep": t.asleep, "robot": t.robot(4), "url": shown(&t.url) })).collect();
        self.shell.bar(&format!("window.state&&state({})", json!({ "tabs": tabs, "front": self.front, "url": url, "back": back, "forward": forward, "loading": f.loading, "private": f.private,
            "saved": self.data.bookmarks.iter().any(|b| b.url == f.url), "secure": f.url.starts_with("https:"), "plain": f.url.starts_with("http:") && !is_internal(&f.url), "rec": self.rec.is_some(), "paused": self.paused, "zoom": (f.zoom * 100.0).round(), "os": self.os, "lang": self.lang })));
    }

    fn command(&mut self, c: &str, v: &Value) {
        let id = v["tab"].as_u64().map_or(self.front, |x| x as u32);
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match c {
            "hi" => {
                self.ready = true;
                let l = if self.data.settings.lang.is_empty() { s("lang") } else { self.data.settings.lang.clone() };
                self.lang = ["uz", "ru"].iter().find(|x| l.starts_with(**x)).unwrap_or(&"en").to_string();
                let lang = self.lang.clone();
                self.shell.menu(&|k| text(&lang, k), false);
                self.changed = true;
            }
            "menu" => { let lang = self.lang.clone(); self.shell.menu(&|k| text(&lang, k), true) }
            "new" => self.open_new(false),
            "private" => self.open_new(true),
            "close" => self.close(id),
            "others" => for t in self.tabs.iter().map(|t| t.id).filter(|t| *t != id).collect::<Vec<_>>() { self.close(t) },
            "reopen" => if let Some(u) = self.closed.pop() { let id = self.add(u, false, false); self.show(id) },
            "show" => self.show(id),
            "move" => if let Some(i) = self.tabs.iter().position(|t| t.id == id) { let t = self.tabs.remove(i); let to = (v["to"].as_u64().unwrap_or(0) as usize).min(self.tabs.len()); self.tabs.insert(to, t); self.changed = true },
            "next" | "prev" => if let Some(i) = self.tabs.iter().position(|t| t.id == self.front) { let n = self.tabs.len(); let id = self.tabs[(i + if c == "next" { 1 } else { n - 1 }) % n].id; self.show(id) },
            "go" => if let Some(u) = store::resolve(&s("text"), &self.data.settings.search) { self.load(self.front, u); self.shell.focus(false) },
            "reload" if self.tabs.iter().any(|t| t.id == id && t.playing_dead) => { let u = self.tab(id).unwrap().url.clone(); self.load(id, u) }
            "back" | "forward" | "reload" | "stop" => { self.shell.nav(id, match c { "back" => Nav::Back, "forward" => Nav::Forward, "reload" => Nav::Reload, _ => Nav::Stop }); if c == "stop" && let Some(t) = self.tab(id) { t.loading = false } self.changed = true }
            "home" => { let u = internal("newtab"); self.load(self.front, u) }
            "focus" => { self.shell.focus(true); self.shell.bar("focusUrl()") }
            "blur" => self.shell.focus(false),
            "suggest" => { let list = self.data.suggest(&s("text")); self.shell.bar(&format!("suggestions({})", json!([s("text"), list]))) }
            "grow" => self.shell.grow(v["h"].as_u64().unwrap_or(0).min(4000) as u32),
            "drag" => self.shell.drag(),
            "bookmark" => {
                let Some(t) = self.tab(self.front) else { return };
                let (url, title) = (t.url.clone(), t.title.clone());
                if url.starts_with("http") || url.starts_with("file") {
                    let had = self.data.bookmarks.len();
                    self.data.bookmarks.retain(|b| b.url != url);
                    if self.data.bookmarks.len() == had { self.data.bookmarks.push(Page { url, title, time: store::now(), count: 0 }) }
                    self.data.dirty = true;
                    self.changed = true;
                }
            }
            "find" if v.is_null() => { self.shell.focus(true); self.shell.bar("openFind()") }
            "find" => { self.finding = s("text"); let back = v["back"] == true; self.shell.js(self.front, &format!("window.find({},false,{back},true)", json!(self.finding))) }
            "zoomin" | "zoomout" | "zoom0" => if let Some(t) = self.tab(self.front) { t.zoom = match c { "zoomin" => (t.zoom + 0.1).min(4.0), "zoomout" => (t.zoom - 0.1).max(0.3), _ => 1.0 }; let z = t.zoom; self.shell.zoom(self.front, z); self.changed = true },
            "print" => self.shell.print(self.front),
            "devtools" => self.shell.devtools(self.front),
            "history" | "bookmarks" | "downloads" | "settings" | "flows" => self.page(c),
            "pause" => { self.paused = !self.paused; if self.paused { let ids: Vec<u64> = self.calls.keys().copied().collect(); for i in ids { if let Some((_, tx)) = self.calls.remove(&i) { let _ = tx.send(Ev::Fail(PAUSED.into())); } } } self.changed = true }
            "record" => if self.rec.is_some() { self.stop_rec() } else {
                let Some(t) = self.tabs.iter().find(|t| t.id == self.front) else { return };
                if !t.url.starts_with("http") || is_internal(&t.url) { return self.toast("rec_where", "", "", "") }
                self.rec = Some((t.id, vec![json!({ "goto": t.url })]));
                self.call(t, 0, &json!({ "op": "rec", "on": true }));
                self.toast("rec_on", "", "", "");
                self.changed = true;
            },
            "outside" => if let Some(u) = self.outside.take() { self.shell.system(&u, false) },
            // Only a file Dino downloaded itself.
            "reveal" | "openfile" => { let p = s("arg"); if self.data.downloads.iter().any(|d| d.path == p && d.state == "done") { self.shell.system(&p, c == "reveal") } }
            "note" => self.toast("flow_failed", &s("text"), "", ""),
            "quit" => { self.save(); self.shell.quit() }
            _ => if let Some(n) = c.strip_prefix("tab").and_then(|n| n.parse::<usize>().ok()) { let i = if n == 9 { self.tabs.len() } else { n.min(self.tabs.len()) }; let id = self.tabs[i - 1].id; self.show(id) },
        }
    }

    fn from_page(&mut self, id: u32, v: Value, from: &str) {
        let front = self.front;
        let Some(t) = self.tab(id) else { return };
        if let Some(cmd) = v["page"].as_str() {
            // Only Dino's own pages, and only at the top: never a site that frames one.
            if is_internal(from) && (is_internal(&t.url) || t.playing_dead) { self.own_page(id, cmd, &v) }
            return;
        }
        if v["n"].as_str() != Some(&t.nonce) { return }
        let call = v["id"].as_u64().unwrap_or(0);
        let k = v["k"].as_u64().unwrap_or(0) as usize;
        let send = |b: &Self, e| if let Some((_, tx)) = b.calls.get(&call) { let _ = tx.send(e); };
        match v["t"].as_str().unwrap_or("") {
            "r" => if let Some((_, tx)) = self.calls.remove(&call) { let _ = tx.send(match v["e"].as_str() { Some(e) => Ev::Fail(e.into()), None => Ev::Done(v["v"].clone()) }); },
            "s" => send(self, Ev::Start(k)),
            "p" => send(self, Ev::Value(k, v["v"].clone())),
            "d" => send(self, Ev::Step(k)),
            "hello" => {
                // A new document: whatever ran in the old one is over.
                self.calls.retain(|_, (t, tx)| *t != id || { let _ = tx.send(Ev::Gone); false });
                // Whoever asked for a page that failed hears it once the error page stands: a load sent earlier could be lost.
                let u = v["u"].as_str().unwrap_or("");
                let why = self.tabs.iter().find(|t| t.id == id).map_or(String::new(), |t| t.why.clone());
                let answer = |tx: &Sender<Ev>| { let _ = tx.send(if u.starts_with(&internal("error?")) { Ev::Fail(why.clone()) } else { Ev::Done(Value::Null) }); };
                // An empty tab may still be starting when a site is asked for: its late greeting is not the site's.
                let empty = u == "about:blank" || is_internal(u) && !u.starts_with(&internal(&format!("error?u={}&", encode(&self.tabs.iter().find(|t| t.id == id).map_or(String::new(), |t| t.url.clone())))));
                if !u.starts_with("chrome-error:") { self.navs.retain(|(t, tx, site)| *t != id || *site && empty || { answer(tx); false }) }
                if self.rec.as_ref().is_some_and(|r| r.0 == id) { let t = self.tabs.iter().find(|t| t.id == id).unwrap(); self.call(t, 0, &json!({ "op": "rec", "on": true })) }
            }
            // The page only hints; the address itself comes from the web view.
            "url" => if let Some(u) = self.shell.url(id) { let t = self.tab(id).unwrap(); if t.url != u && !u.is_empty() { t.url = u.clone(); let (title, private) = (t.title.clone(), t.private); if !private && u.starts_with("http") { self.data.visit(&u, &title) } self.changed = true } },
            "icon" => { let u = v["u"].as_str().unwrap_or(""); if (u.starts_with("http") || u.starts_with("data:image/")) && u.len() < 20000 { t.icon = u.into(); self.changed = true } }
            "key" => if let Some(k) = v["k"].as_str() { let k = k.to_string(); self.command(&k, &Value::Null) },
            "idle" => if v["ok"] == true && id != front && t.used.elapsed() > Duration::from_secs(600) { t.asleep = true; self.shell.close(id); self.changed = true },
            "rec" => if let Some((tab, steps)) = &mut self.rec && *tab == id && steps.len() < 500 {
                let s = &v["s"];
                if let (Some(a), Some(b)) = (s["fill"].as_object(), steps.last_mut().and_then(|x| x.get_mut("fill")).and_then(Value::as_object_mut)) { for (k, x) in a { b.insert(k.clone(), x.clone()); } } else { steps.push(s.clone()) }
            },
            _ => {}
        }
    }

    /// Commands of the built-in pages.
    fn own_page(&mut self, id: u32, cmd: &str, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match cmd {
            "data" => {}
            "open" => { let u = s("url"); if let Some(u) = store::resolve(&u, &self.data.settings.search) { if v["new"] == true { let i = self.add(u, false, false); self.show(i) } else { self.load(id, u) } } return }
            "forget" => { let u = s("url"); match s("what").as_str() { "history" => self.data.history.retain(|p| p.url != u), "bookmarks" => self.data.bookmarks.retain(|p| p.url != u), "downloads" => self.data.downloads.retain(|d| d.path != u), "flows" => { self.data.flows.remove(&u); } _ => {} } self.data.dirty = true }
            "clear" => { self.data.history.clear(); self.data.downloads.clear(); self.closed.clear(); self.shell.clear(); self.data.dirty = true; self.save() }
            "set" => {
                let x = &mut self.data.settings;
                match s("key").as_str() { "search" => x.search = s("value"), "lang" => x.lang = s("value"), "home" => x.home = s("value"), "restore" => x.restore = v["value"] == true, "sleep" => x.sleep = v["value"] == true, "ai" => x.ai = v["value"] == true, _ => {} }
                self.data.dirty = true;
                self.save();
                self.shell.bar("hi()");
            }
            "file" => return self.command("openfile", &json!({ "arg": s("path") })),
            "reveal" => return self.command("reveal", &json!({ "arg": s("path") })),
            "rename" => { if let (Some(f), n) = (self.data.flows.remove(&s("url")), s("to")) { self.data.flows.insert(if n.trim().is_empty() { s("url") } else { n.trim().into() }, f); self.data.dirty = true } }
            "run" => {
                let i = self.add(internal("newtab"), false, false);
                self.show(i);
                let (name, args) = (s("url"), v["args"].clone());
                crate::mcp::run_flow(i, name, args);
                return;
            }
            "command" => return self.command(&s("name"), &Value::Null),
            _ => return,
        }
        let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
        let d = &self.data;
        let newest = |l: &[Page], n: usize| json!(l.iter().rev().take(n).collect::<Vec<_>>());
        let out = match t.url.strip_prefix(HOME).unwrap_or("").split('?').next().unwrap_or("") {
            "history" => json!({ "history": newest(&d.history, 1000) }),
            "bookmarks" => json!({ "bookmarks": newest(&d.bookmarks, 5000) }),
            "downloads" => json!({ "downloads": d.downloads.iter().rev().collect::<Vec<_>>() }),
            "flows" => json!({ "flows": d.flows }),
            "settings" => json!({ "settings": d.settings, "mcp": crate::mcp::how() }),
            _ => { let mut h: Vec<&Page> = d.history.iter().collect(); h.sort_by_key(|p| std::cmp::Reverse(p.count)); let mut seen = std::collections::HashSet::new(); h.retain(|p| seen.insert(url::Url::parse(&p.url).ok().and_then(|u| u.host_str().map(String::from)))); h.truncate(8);
                json!({ "top": if t.private { vec![] } else { h }, "bookmarks": if t.private { json!([]) } else { newest(&d.bookmarks, 8) }, "private": t.private }) }
        };
        // Checked again inside the page: it may have moved on by the time this arrives.
        self.shell.js(id, &format!("if(location.href.startsWith({HOME:?}))show({})", json!({ "lang": self.lang, "os": self.os, "version": env!("CARGO_PKG_VERSION"), "data": out })));
    }

    fn ask(&mut self, a: Ask, tx: Sender<Ev>) {
        if !self.data.settings.ai { let _ = tx.send(Ev::Fail("AI control is off in Dino's settings".into())); return }
        if self.paused && !matches!(a, Ask::Tab(_) | Ask::Tabs) { let _ = tx.send(Ev::Fail(PAUSED.into())); return }
        let have = |b: &Self, id: u32| b.tabs.iter().any(|t| t.id == id);
        let ok = |v: Value| { let _ = tx.send(Ev::Done(v)); };
        let no = |s: String| { let _ = tx.send(Ev::Fail(s)); };
        match a {
            Ask::Tab(t) => { let id = t.unwrap_or(self.front); if have(self, id) { ok(json!(id)) } else { no(format!("there is no tab {id}")) } }
            Ask::Tabs => ok(json!(self.tabs.iter().map(|t| json!({ "tab": t.id, "title": t.title, "url": shown(&t.url), "front": t.id == self.front, "asleep": t.asleep, "private": t.private })).collect::<Vec<_>>())),
            Ask::New(u, private) => {
                let url = if u.is_empty() { internal("newtab") } else { match store::resolve(&u, &self.data.settings.search) { Some(u) => u, None => return no("bad address".into()) } };
                let site = is_site(&url);
                let id = self.add(url, private, false);
                self.tab(id).unwrap().agent_at = Some(Instant::now());
                self.navs.push((id, tx.clone(), site));
                let _ = tx.send(Ev::Value(id as usize, Value::Null));
                self.place();
            }
            Ask::Close(id) => if have(self, id) { self.close(id); ok(Value::Null) } else { no(format!("there is no tab {id}")) },
            Ask::Front(id) => if have(self, id) { self.show(id); ok(Value::Null) } else { no(format!("there is no tab {id}")) },
            Ask::Load(id, u) => {
                let Some(url) = store::resolve(&u, &self.data.settings.search) else { return no("bad address".into()) };
                if !have(self, id) { return no(format!("there is no tab {id}")) }
                // Only the part after # differs: no new document will come.
                let same = self.tabs.iter().any(|t| t.id == id && url.contains('#') && !t.asleep && t.url.split('#').next() == url.split('#').next());
                self.tab(id).unwrap().agent_at = Some(Instant::now());
                if same { ok(Value::Null) } else { self.navs.push((id, tx, is_site(&url))) }
                self.load(id, url);
                self.place();
            }
            Ask::Nav(id, n) => if have(self, id) {
                let (b, f) = self.shell.can(id);
                if n == Nav::Back && !b || n == Nav::Forward && !f { return no("there is no page that way".into()) }
                self.navs.push((id, tx, false));
                self.shell.nav(id, n)
            } else { no(format!("there is no tab {id}")) },
            Ask::Run(id, call, op) => {
                self.wake(id);
                let Some(t) = self.tab(id) else { return no(format!("there is no tab {id}")) };
                let idle = !t.robot(4);
                t.agent_at = Some(Instant::now());
                self.calls.insert(call, (id, tx));
                if id != self.front && idle { self.place() }
                self.changed |= idle;
                let t = self.tabs.iter().find(|t| t.id == id).unwrap();
                self.call(t, call, &op);
            }
            Ask::Shot(id, call) => {
                self.wake(id);
                let Some(t) = self.tab(id) else { return no(format!("there is no tab {id}")) };
                t.agent_at = Some(Instant::now());
                self.calls.insert(call, (id, tx));
                self.place();
                self.shell.shot(id, call);
            }
            Ask::Flows => ok(json!(self.data.flows.iter().map(|(k, f)| json!({ "name": k, "steps": f.steps.len(), "runs": f.runs, "needs": crate::mcp::holes(&json!(f.steps)) })).collect::<Vec<_>>())),
            Ask::Flow(n) => match self.data.flows.get_mut(&n) { Some(f) => { f.runs += 1; let s = json!(f.steps); self.data.dirty = true; ok(s) } None => no(format!("there is no flow {n:?}")) },
            Ask::SaveFlow(n, steps) => { self.data.flows.insert(n, Flow { steps, time: store::now(), runs: 0 }); self.data.dirty = true; ok(Value::Null) }
            Ask::DropFlow(n) => { self.data.dirty = true; if self.data.flows.remove(&n).is_some() { ok(Value::Null) } else { no(format!("there is no flow {n:?}")) } }
        }
    }
}
pub const PAUSED: &str = "the person paused AI control in Dino; ask them to press the robot button";

pub fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { s.push(if i <= c.len() { A[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' }) }
    }
    s
}
#[cfg(test)]
mod tests {
    #[test]
    fn base64_matches_the_standard() { for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy")] { assert_eq!(super::base64(a.as_bytes()), b) } }
}
