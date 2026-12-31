use crate::{HOME, encode, internal, is_internal, random, shield, shown, store::{self, Data, Download, Flow, Group, Page}};
use serde_json::{Value, json};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, sync::mpsc::Sender, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Nav { Back, Forward, Reload, Stop }

/// What each system has to provide. Everything runs on the UI thread.
pub trait Shell {
    /// Makes the web view of a tab. `agent` must run in every document and frame before the page's scripts.
    fn open(&mut self, tab: u32, url: &str, private: bool, agent: &str);
    fn close(&mut self, tab: u32);
    /// Shows one tab, or a pair side by side with `tab` as one of them. Tabs in `awake` stay alive out of sight, all others are hidden.
    fn front(&mut self, tab: u32, pair: Option<(u32, u32)>, awake: &[u32]);
    /// Room for the panels: width of the tab list on the left, of the AI panel on the right, and the height of the bar.
    fn frame(&mut self, _left: u32, _right: u32, _top: u32) {}
    /// Runs code in the bar and in the open panels.
    fn all(&self, code: &str) { self.bar(code) }
    /// Whether ads and trackers are kept out of a tab.
    fn shield(&self, tab: u32, on: bool);
    /// "light", "dark" or "" for the system's.
    fn theme(&self, _name: &str) {}
    /// The computer's state for the start page: {os, chip, cores, cpu, memory: [used, all], disk: [free, all], battery, charging}. Unknown things are left out.
    fn sys(&self) -> Value { Value::Null }
    /// A small menu at the pointer: (command, label), an empty command is a line.
    fn pick(&self, items: &[(String, String)]);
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
    /// What an AI is doing, for its panel.
    Ai(Value),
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
    pin: bool, group: u32, reads: bool,
}
impl Tab { fn robot(&self, secs: u64) -> bool { self.agent_at.is_some_and(|t| t.elapsed() < Duration::from_secs(secs)) } }

pub struct Browser<S: Shell> {
    pub shell: S, pub tabs: Vec<Tab>, pub front: u32, pub data: Data,
    /// Sites where a private tab does the opposite of the saved choice.
    open: Vec<String>, closed: Vec<String>, next: u32, calls: HashMap<u64, (u32, Sender<Ev>)>, navs: Vec<(u32, Sender<Ev>, bool)>,
    paused: bool, rec: Option<(u32, Vec<Value>)>, lang: String, outside: Option<String>, changed: bool, os: &'static str, finding: String, ready: bool,
    split: Option<(u32, u32)>, panel: bool, log: VecDeque<Value>,
}

/// Shortcuts the page's agent and the bar pass on. On macOS the menu bar already does it.
#[cfg(target_os = "macos")]
pub const KEYS: &str = r#"{"ctrl+tab":"next","ctrl+shift+tab":"prev"}"#;
#[cfg(not(target_os = "macos"))]
pub const KEYS: &str = r#"{"ctrl+t":"new","ctrl+shift+n":"private","ctrl+w":"close","ctrl+shift+t":"reopen","ctrl+l":"focus","ctrl+k":"palette","f9":"reader","alt+d":"focus","f6":"focus","ctrl+r":"reload","f5":"reload","ctrl+f":"find","ctrl+d":"bookmark","ctrl+h":"history","ctrl+shift+o":"bookmarks","ctrl+j":"downloads","ctrl+p":"print","ctrl+shift+i":"devtools","f12":"devtools","ctrl+tab":"next","ctrl+shift+tab":"prev","alt+arrowleft":"back","alt+arrowright":"forward","ctrl+=":"zoomin","ctrl+shift++":"zoomin","ctrl+-":"zoomout","ctrl+0":"zoom0","ctrl+1":"tab1","ctrl+2":"tab2","ctrl+3":"tab3","ctrl+4":"tab4","ctrl+5":"tab5","ctrl+6":"tab6","ctrl+7":"tab7","ctrl+8":"tab8","ctrl+9":"tab9"}"#;

const TEXT: &str = include_str!("../ui/text.js");
fn text(lang: &str, key: &str) -> String {
    static T: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    let t = T.get_or_init(|| serde_json::from_str(TEXT.trim().trim_start_matches("const TEXT =").trim_end_matches(';')).unwrap_or_default());
    t[lang][key].as_str().or(t["en"][key].as_str()).unwrap_or(key).into()
}

fn is_site(url: &str) -> bool { !is_internal(url) && url != "about:blank" }

impl<S: Shell> Browser<S> {
    pub fn new(shell: S, data: Data, os: &'static str) -> Self {
        Self { shell, tabs: vec![], front: 0, data, open: vec![], closed: vec![], next: 1, calls: HashMap::new(), navs: vec![], paused: false, rec: None, lang: "en".into(), outside: None, changed: true, os, finding: String::new(), ready: false, split: None, panel: false, log: VecDeque::new() }
    }
    /// Brings back the last session; its tabs load only when opened.
    pub fn start(&mut self, urls: &[String]) {
        self.shell.theme(&self.data.settings.theme);
        self.frame();
        if self.data.settings.restore {
            for p in std::mem::take(&mut self.data.session) { let id = self.add(p.url, false, true); let t = self.tab(id).unwrap(); t.title = p.title; t.pin = p.pin; t.group = p.group }
            self.tidy();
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
        self.tabs.insert(at, Tab { id, title: String::new(), icon: String::new(), loading: false, private, asleep: true, playing_dead: false, used: Instant::now(), agent_at: None, zoom: 1.0, nonce: random(), name: format!("_{}", &random()[..12]), why: String::new(), left: String::new(), pin: false, group: 0, reads: false, url });
        if !asleep { self.tidy(); self.wake(id) }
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
        self.guard(id);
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
        if let Some((a, b)) = self.pair() { self.wake(a); self.wake(b) }
        self.place();
        self.shell.title(&title);
        self.changed = true;
    }
    fn place(&mut self) {
        let awake: Vec<u32> = self.tabs.iter().filter(|t| t.id != self.front && !t.asleep && t.robot(60)).map(|t| t.id).collect();
        self.shell.front(self.front, self.pair(), &awake);
    }
    /// The two tabs side by side, while one of them is in front.
    fn pair(&self) -> Option<(u32, u32)> { self.split.filter(|p| p.0 == self.front || p.1 == self.front) }
    fn frame(&mut self) {
        if self.os == "android" { return }
        let v = self.data.settings.vertical;
        self.shell.frame(if v { 236 } else { 0 }, if self.panel { 340 } else { 0 }, if v { 50 } else { 88 });
    }
    fn shielded(&self, t: &Tab) -> bool { let h = shield::host(&t.url); self.data.settings.shield && self.data.open.contains(&h) == (t.private && self.open.contains(&h)) }
    fn guard(&self, id: u32) { if let Some(t) = self.tabs.iter().find(|t| t.id == id) { self.shell.shield(id, self.shielded(t)) } }
    /// Pinned tabs come first, and the tabs of a group stand together where its first one is.
    fn tidy(&mut self) {
        self.tabs.sort_by_key(|t| !t.pin);
        let mut i = 0;
        while i < self.tabs.len() {
            let g = self.tabs[i].group;
            i += 1;
            if g == 0 { continue }
            for j in i..self.tabs.len() { if self.tabs[j].group == g { let t = self.tabs.remove(j); self.tabs.insert(i, t); i += 1 } }
        }
        self.data.groups.retain(|g| self.tabs.iter().any(|t| t.group == g.id));
        self.changed = true;
    }
    fn close(&mut self, id: u32) {
        let Some(i) = self.tabs.iter().position(|t| t.id == id) else { return };
        let t = self.tabs.remove(i);
        if !t.asleep { self.shell.close(id) }
        if !t.private && !is_internal(&t.url) { self.closed.push(t.url) }
        self.gone(id, "the tab was closed");
        if !self.tabs.iter().any(|t| t.private) { self.open.clear(); self.data.downloads.retain(|d| !d.private) }
        if self.split.is_some_and(|p| p.0 == id || p.1 == id) { self.split = None; if self.front != id { self.place() } }
        self.tidy();
        if self.rec.as_ref().is_some_and(|r| r.0 == id) { self.stop_rec() }
        self.changed = true;
        if self.tabs.is_empty() { return if self.os == "android" { self.open_new(false) } else { self.save(); self.shell.quit() } }
        if self.front == id { let n = self.tabs[i.min(self.tabs.len() - 1)].id; if let Some(g) = self.data.groups.iter_mut().find(|g| g.shut && self.tabs.iter().any(|t| t.id == n && t.group == g.id)) { g.shut = false } self.show(n) }
    }
    /// First steps out of the closing tabs, so none of them wakes up only to be closed.
    fn close_all(&mut self, mut ids: Vec<u32>) {
        if ids.contains(&self.front) {
            let at = self.tabs.iter().position(|t| t.id == self.front).unwrap_or(0);
            match self.tabs.iter().enumerate().filter(|(_, t)| !ids.contains(&t.id)).min_by_key(|(i, _)| i.abs_diff(at)).map(|(_, t)| t.id) { Some(n) => self.show(n), None => { let f = self.front; ids.sort_by_key(|i| *i == f) } }
        }
        for i in ids { self.close(i) }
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
        self.data.session = keep.iter().map(|t| Page { url: t.url.clone(), title: t.title.clone(), pin: t.pin, group: t.group, ..Default::default() }).collect();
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
                    t.loading = true; t.reads = false;
                }
                self.guard(id);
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
                let group = self.tab(from).map_or(0, |t| t.group);
                let id = self.add(url, private, false);
                if group > 0 { self.tab(id).unwrap().group = group; self.tidy() }
                if robot { self.tab(id).unwrap().agent_at = Some(Instant::now()); self.place() } else { self.show(id) }
            }
            Msg::Outside(id, url) => if id == self.front { self.outside = Some(url.clone()); self.toast("outside", url.split(':').next().unwrap_or(""), "outside", "") },
            Msg::Download(id, url, path) => {
                if let Some(t) = self.tabs.iter().find(|t| t.id == id) { self.call(t, 0, &json!({ "op": "stay" })) }
                self.toast("dl_start", &path.file_name().unwrap_or_default().to_string_lossy(), "", "");
                self.data.downloads.push(Download { url, path: path.to_string_lossy().into(), time: store::now(), state: "going".into(), private: self.tabs.iter().any(|t| t.id == id && t.private) });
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
                // Tabs nobody looked at for a while are asked whether they can sleep. A private one would lose its sign-in.
                if self.data.settings.sleep {
                    for t in self.tabs.iter().filter(|t| t.id != self.front && !t.asleep && !t.private && !self.pair().is_some_and(|p| p.0 == t.id || p.1 == t.id) && t.used.elapsed() > SLEEP && !t.robot(600) && t.url.starts_with("http")) { self.call(t, 0, &json!({ "op": "idle" })) }
                }
                if self.data.dirty { self.save() }
                self.changed |= self.tabs.iter().any(|t| t.agent_at.is_some());
                for t in &mut self.tabs { if t.agent_at.is_some_and(|a| a.elapsed() > Duration::from_secs(600)) { t.agent_at = None } }
            }
            Msg::Save => self.save(),
            Msg::Ai(v) => {
                // The end of a call completes its line.
                match self.log.iter_mut().rev().find(|x| x["n"] == v["n"]) {
                    Some(x) => { x["ms"] = v["ms"].clone(); if x["private"] != true { x["why"] = v["why"].clone() } else if !v["why"].is_null() { x["why"] = json!("…") } }
                    None if v["tool"].is_null() => return, // The list was cleared during the call.
                    None => { let mut v = v.clone(); if v["tab"].is_null() { v["tab"] = json!(self.front) } if self.tabs.iter().any(|t| t.private && json!(t.id) == v["tab"]) { v["text"] = json!(""); v["private"] = json!(true) } v["at"] = json!(store::now()); self.log.push_back(v); if self.log.len() > 200 { self.log.pop_front(); } }
                }
                if let Some(x) = self.log.iter().rev().find(|x| x["n"] == v["n"]) { self.ai(&json!([x])) }
            }
        }
        if self.changed { self.changed = false; self.state() }
    }

    /// The AI panel is a panel on a computer and a page on a phone.
    fn ai(&self, list: &Value) { self.panels(&format!("window.ai&&ai({list})")) }
    /// Runs code wherever the AI list is shown: in the panel, and in the page phones use for it.
    fn panels(&self, code: &str) {
        if self.panel { self.shell.all(code) }
        for t in self.tabs.iter().filter(|t| t.url == internal("ai") && !t.asleep) { self.shell.js(t.id, &format!("if(location.href.startsWith({HOME:?})){{{code}}}")) }
    }

    fn state(&self) {
        let Some(f) = self.tabs.iter().find(|t| t.id == self.front) else { return };
        let (back, forward) = if f.asleep { (false, false) } else { self.shell.can(f.id) };
        let url = if f.playing_dead { f.url.clone() } else { shown(&f.url) };
        let tabs: Vec<Value> = self.tabs.iter().map(|t| json!({ "id": t.id, "title": t.title, "icon": t.icon, "loading": t.loading, "private": t.private, "asleep": t.asleep, "robot": t.robot(4), "url": shown(&t.url), "pin": t.pin, "group": t.group })).collect();
        let host = shield::host(&f.url);
        let s = &self.data.settings;
        self.shell.all(&format!("window.state&&state({})", json!({ "tabs": tabs, "front": self.front, "url": url, "back": back, "forward": forward, "loading": f.loading, "private": f.private,
            "saved": self.data.bookmarks.iter().any(|b| b.url == f.url), "secure": f.url.starts_with("https:"), "plain": f.url.starts_with("http:") && !is_internal(&f.url), "rec": self.rec.is_some(), "paused": self.paused, "zoom": (f.zoom * 100.0).round(), "os": self.os, "lang": self.lang,
            "groups": self.data.groups, "pair": self.pair(), "panel": self.panel, "vertical": s.vertical, "reads": f.reads, "theme": s.theme, "color": s.color,
            "shield": if !s.shield || host.is_empty() || is_internal(&f.url) { Value::Null } else { json!(self.shielded(f)) } })));
    }

    /// Commands of the small menus: "@12:pin", "@3:g_shut".
    fn picked(&mut self, id: u32, c: &str) {
        let Some((c, arg)) = Some(c.split_once('=').unwrap_or((c, ""))) else { return };
        match c {
            "pin" => { if let Some(t) = self.tab(id) { t.pin = !t.pin; if t.pin { t.group = 0 } } self.tidy() }
            "g_new" => {
                let g = self.data.groups.iter().map(|g| g.id).max().unwrap_or(0) + 1;
                self.data.groups.push(Group { id: g, color: (g - 1) % 6, ..Default::default() });
                if let Some(t) = self.tab(id) { t.group = g; t.pin = false }
                self.tidy();
                self.state();
                self.changed = false;
                self.shell.all(&format!("window.nameGroup&&nameGroup({g})"));
            }
            "g_add" => { if let (Some(t), Ok(g)) = (self.tab(id), arg.parse()) { t.group = g; t.pin = false } self.tidy() }
            "g_out" => { if let Some(t) = self.tab(id) { t.group = 0 } self.tidy() }
            "g_shut" => { if let Some(g) = self.data.groups.iter_mut().find(|g| g.id == id) { g.shut = !g.shut } self.changed = true }
            "g_color" => { if let Some(g) = self.data.groups.iter_mut().find(|g| g.id == id) { g.color = (g.color + 1) % 6 } self.changed = true }
            "g_name" => self.shell.all(&format!("window.nameGroup&&nameGroup({id})")),
            "g_free" => { for t in self.tabs.iter_mut().filter(|t| t.group == id) { t.group = 0 } self.tidy() }
            "g_close" => { let l = self.tabs.iter().filter(|t| t.group == id).map(|t| t.id).collect(); self.close_all(l) }
            "split" => if id != self.front && self.tabs.iter().any(|t| t.id == id) { self.split = Some((self.front, id)); self.show(self.front) },
            "unsplit" => { self.split = None; self.place(); self.changed = true }
            "dup" => if let Some(u) = self.tab(id).map(|t| t.url.clone()) { let (p, g) = self.tab(id).map_or((false, 0), |t| (t.private, t.group)); let n = self.add(u, p, false); self.tab(n).unwrap().group = g; self.tidy(); self.show(n) },
            _ => self.command(c, &json!({ "tab": id })),
        }
        self.data.dirty = true;
    }

    fn command(&mut self, c: &str, v: &Value) {
        if let Some((id, c)) = c.strip_prefix('@').and_then(|r| r.split_once(':')) { if let Ok(id) = id.parse() { self.picked(id, c) } return }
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
                if self.data.settings.updates && store::now().saturating_sub(self.data.asked) > 86400 { self.shell.bar("window.newest&&newest()") }
            }
            "menu" => { let lang = self.lang.clone(); self.shell.menu(&|k| text(&lang, k), true) }
            "new" => self.open_new(false),
            "private" => self.open_new(true),
            "close" => self.close(id),
            "others" => { self.show(id); let l = self.tabs.iter().map(|t| t.id).filter(|t| *t != id).collect(); self.close_all(l) }
            "reopen" => if let Some(u) = self.closed.pop() { let id = self.add(u, false, false); self.show(id) },
            "show" => self.show(id),
            "move" => if let Some(i) = self.tabs.iter().position(|t| t.id == id) { let t = self.tabs.remove(i); let to = (v["to"].as_u64().unwrap_or(0) as usize).min(self.tabs.len()); self.tabs.insert(to, t); self.tidy() },
            "next" | "prev" => if let Some(i) = self.tabs.iter().position(|t| t.id == self.front) { let n = self.tabs.len(); let id = self.tabs[(i + if c == "next" { 1 } else { n - 1 }) % n].id; self.show(id) },
            "go" => if let Some(u) = store::resolve(&s("text"), &self.data.settings.search) { self.load(self.front, u); self.shell.focus(false) },
            "reload" if self.tabs.iter().any(|t| t.id == id && t.playing_dead) => { let u = self.tab(id).unwrap().url.clone(); self.load(id, u) }
            "back" | "forward" | "reload" | "stop" => { self.shell.nav(id, match c { "back" => Nav::Back, "forward" => Nav::Forward, "reload" => Nav::Reload, _ => Nav::Stop }); if c == "stop" && let Some(t) = self.tab(id) { t.loading = false } self.changed = true }
            "home" => { let u = internal("newtab"); self.load(self.front, u) }
            "focus" => { self.shell.focus(true); self.shell.bar("focusUrl()") }
            "blur" => self.shell.focus(false),
            "suggest" => {
                let t = s("text").to_lowercase();
                let words: Vec<&str> = t.split_whitespace().collect();
                let mut list: Vec<Value> = self.tabs.iter().filter(|x| x.id != self.front && !words.is_empty() && !is_internal(&x.url)).filter(|x| { let y = format!("{} {}", x.url, x.title).to_lowercase(); words.iter().all(|w| y.contains(w)) }).take(3).map(|x| json!({ "url": x.url, "title": x.title, "tab": x.id })).collect();
                list.extend(self.data.suggest(&t));
                self.shell.bar(&format!("suggestions({})", json!([s("text"), list]))) }
            "grow" => self.shell.grow(v["h"].as_u64().unwrap_or(0).min(4000) as u32),
            "drag" => self.shell.drag(),
            "bookmark" => {
                let Some(t) = self.tab(self.front) else { return };
                let (url, title) = (t.url.clone(), t.title.clone());
                if url.starts_with("http") || url.starts_with("file") {
                    let had = self.data.bookmarks.len();
                    self.data.bookmarks.retain(|b| b.url != url);
                    if self.data.bookmarks.len() == had { self.data.bookmarks.push(Page { url, title, time: store::now(), ..Default::default() }) }
                    self.data.dirty = true;
                    self.changed = true;
                }
            }
            "find" if v["text"].is_null() => { self.shell.focus(true); self.shell.bar("openFind()") }
            "find" => { self.finding = s("text"); let back = v["back"] == true; self.shell.js(self.front, &format!("window.find({},false,{back},true)", json!(self.finding))) }
            "zoomin" | "zoomout" | "zoom0" => if let Some(t) = self.tab(self.front) { t.zoom = match c { "zoomin" => (t.zoom + 0.1).min(4.0), "zoomout" => (t.zoom - 0.1).max(0.3), _ => 1.0 }; let z = t.zoom; self.shell.zoom(self.front, z); self.changed = true },
            "print" => self.shell.print(self.front),
            "devtools" => self.shell.devtools(self.front),
            "history" | "bookmarks" | "downloads" | "settings" | "flows" => self.page(c),
            "look" => { self.changed = true; self.ai(&json!(self.log)) }
            "forgetlog" => self.log.clear(),
            "tabmenu" => {
                let Some(t) = self.tabs.iter().find(|t| t.id == id) else { return };
                let l = |k: &str| text(&self.lang, k);
                let mut m = vec![(if t.pin { "unpin" } else { "pin" }, "pin".to_string(), String::new())];
                m.push(("", String::new(), String::new()));
                m.push(("g_new", "g_new".into(), String::new()));
                for g in self.data.groups.iter().filter(|g| g.id != t.group) { m.push(("g_add", format!("g_add={}", g.id), if g.name.is_empty() { format!("{} {}", l("group"), g.id) } else { g.name.clone() })) }
                if t.group > 0 { m.push(("g_out", "g_out".into(), String::new())) }
                m.push(("", String::new(), String::new()));
                if self.os != "android" { if self.pair().is_some_and(|p| p.0 == id || p.1 == id) { m.push(("unsplit", "unsplit".into(), String::new())) } else if id != self.front { m.push(("split", "split".into(), String::new())) } }
                m.push(("dup", "dup".into(), String::new()));
                m.push(("", String::new(), String::new()));
                m.push(("others", "others".into(), String::new()));
                m.push(("close", "close".into(), String::new()));
                let items: Vec<(String, String)> = m.iter().map(|(k, c, more)| if k.is_empty() { Default::default() } else { (format!("@{id}:{c}"), format!("{}{}{more}", l(k), if more.is_empty() { "" } else { " " })) }).collect();
                self.shell.pick(&items);
            }
            "groupmenu" => {
                let g = v["group"].as_u64().unwrap_or(0);
                let items: Vec<(String, String)> = ["g_name", "g_color", "g_free", "", "g_close"].iter().map(|k| if k.is_empty() { Default::default() } else { (format!("@{g}:{k}"), text(&self.lang, k)) }).collect();
                self.shell.pick(&items);
            }
            "named" => { let (g, n) = (v["group"].as_u64().unwrap_or(0) as u32, s("name")); if let Some(g) = self.data.groups.iter_mut().find(|x| x.id == g) { g.name = n.trim().chars().take(40).collect() } self.data.dirty = true; self.changed = true }
            // The palette has no tab to split with, so it takes the next one.
            "split" => if self.pair().is_some() { self.picked(self.front, "unsplit") } else if let Some(o) = self.tabs.iter().position(|t| t.id == self.front).and_then(|i| self.tabs.get(i + 1).or(if i > 0 { self.tabs.get(i - 1) } else { None })).map(|t| t.id) { self.picked(o, "split") } else { let f = self.front; let id = self.add(internal("newtab"), false, false); self.split = Some((f, id)); self.show(id) },
            "vertical" => { self.data.settings.vertical = !self.data.settings.vertical; self.data.dirty = true; self.frame(); self.changed = true }
            "panel" => if self.os == "android" { self.page("ai") } else { self.panel = !self.panel; self.frame(); self.changed = true },
            "palette" => { self.shell.focus(true); self.shell.bar("openPalette()") }
            "reader" => { let dark = &self.data.settings.theme; if self.tabs.iter().any(|t| t.id == self.front && t.url.starts_with("http")) { self.shell.js(self.front, &include_str!("../ui/reader.js").replace("/*ARGS*/", &json!([dark, text(&self.lang, "close"), text(&self.lang, "no_text")]).to_string())) } }
            "shield" => {
                let u = self.tab(self.front).map(|t| t.url.clone()).unwrap_or_default();
                let h = shield::host(&u);
                if h.is_empty() || !self.data.settings.shield { return }
                // What is switched in a private tab is forgotten with the last of them.
                let open = if self.tab(self.front).is_some_and(|t| t.private) { &mut self.open } else { &mut self.data.open };
                let had = open.len();
                open.retain(|x| *x != h);
                if open.len() == had { open.push(h) }
                self.data.dirty = true;
                for id in self.tabs.iter().filter(|t| !t.asleep).map(|t| t.id).collect::<Vec<_>>() { self.guard(id) }
                self.shell.nav(self.front, Nav::Reload);
                self.changed = true;
            }
            // The bar has asked for the newest version: the answer is only a number.
            "newest" => { let n = s("version"); let v = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(); self.data.asked = store::now(); self.data.dirty = true; if v(&n) > v(env!("CARGO_PKG_VERSION")) { self.toast("newer", &n, "getnew", "") } }
            "getnew" => { let id = self.add("https://dinobrowser.web.app/#download".into(), false, false); self.show(id) }
            "pause" => { self.paused = !self.paused; if self.paused { let ids: Vec<u64> = self.calls.keys().copied().collect(); for i in ids { if let Some((_, tx)) = self.calls.remove(&i) { let _ = tx.send(Ev::Fail(PAUSED.into())); } } for t in self.tabs.iter().filter(|t| !t.asleep) { self.call(t, 0, &json!({ "op": "halt" })) } } self.changed = true }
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
            "icon" => { let u = v["u"].as_str().unwrap_or(""); if (u.starts_with("http") || u.starts_with("data:image/")) && u.len() < 20000 && (!t.private || u.starts_with("data:")) { t.icon = u.into(); let (h, private) = (shield::host(&t.url), t.private); if !private && u.len() < 500 && !h.is_empty() { if self.data.icons.len() > 1000 { self.data.icons.clear() } self.data.icons.insert(h, u.into()); } self.changed = true } }
            "text" => { t.reads = true; self.changed |= id == front }
            // A press in the other half of a split.
            "touch" => if id != front && self.pair().is_some_and(|p| p.0 == id || p.1 == id) { self.show(id) },
            "key" => if let Some(k) = v["k"].as_str() { let k = k.to_string(); self.command(&k, &Value::Null) },
            "idle" => if v["ok"] == true && id != front && t.used.elapsed() > SLEEP { t.asleep = true; self.shell.close(id); self.changed = true },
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
            "sys" => {
                let mut v = self.shell.sys();
                v["tabs"] = json!([self.tabs.len(), self.tabs.iter().filter(|t| t.asleep).count()]);
                self.shell.js(id, &format!("if(location.href.startsWith({HOME:?})&&window.sys)sys({v})"));
                return;
            }
            "open" => { let u = s("url"); if let Some(u) = store::resolve(&u, &self.data.settings.search) { if v["new"] == true { let i = self.add(u, false, false); self.show(i) } else { self.load(id, u) } } return }
            "forget" => { let u = s("url"); match s("what").as_str() { "history" => self.data.history.retain(|p| p.url != u), "bookmarks" => self.data.bookmarks.retain(|p| p.url != u), "downloads" => self.data.downloads.retain(|d| d.path != u), "flows" => { self.data.flows.remove(&u); } _ => {} } self.data.dirty = true }
            "clear" => { self.data.history.clear(); self.data.downloads.clear(); self.closed.clear(); self.data.icons.clear(); self.log.clear(); self.panels("typeof aiWipe==='function'&&aiWipe()"); self.shell.clear(); self.data.dirty = true; self.save() }
            "set" => {
                let x = &mut self.data.settings;
                match s("key").as_str() { "search" => x.search = s("value"), "lang" => x.lang = s("value"), "home" => x.home = s("value"), "restore" => x.restore = v["value"] == true, "sleep" => x.sleep = v["value"] == true, "updates" => x.updates = v["value"] == true, "shield" => x.shield = v["value"] == true, "vertical" => x.vertical = v["value"] == true, "theme" => x.theme = s("value"), "color" => x.color = s("value"), "ai" => x.ai = v["value"] == true, _ => {} }
                self.data.dirty = true;
                self.save();
                match s("key").as_str() { "theme" => { let t = self.data.settings.theme.clone(); self.shell.theme(&t) } "vertical" => self.frame(), "shield" => for t in self.tabs.iter().filter(|t| !t.asleep) { self.guard(t.id) }, _ => {} }
                self.shell.bar("hi()");
            }
            "panel" | "settings" => return self.command(cmd, &Value::Null),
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
            "ai" => json!({ "log": self.log }),
            "settings" => json!({ "settings": d.settings, "mcp": crate::mcp::how() }),
            _ => { let mut h: Vec<&Page> = d.history.iter().collect(); h.sort_by_key(|p| std::cmp::Reverse(p.count)); let mut seen = std::collections::HashSet::new(); h.retain(|p| seen.insert(url::Url::parse(&p.url).ok().and_then(|u| u.host_str().map(String::from)))); h.truncate(8);
                let again: Vec<Value> = if t.private { vec![] } else { d.history.iter().rev().filter(|p| !h.iter().any(|x| x.url == p.url)).take(4).map(|p| json!({ "url": p.url, "title": p.title, "time": p.time })).collect() };
                json!({ "top": if t.private { vec![] } else { h }, "bookmarks": if t.private { json!([]) } else { newest(&d.bookmarks, 8) }, "private": t.private, "again": again, "ai": d.settings.ai, "calls": self.log.len(), "shield": d.settings.shield, "icons": if t.private { json!({}) } else { json!(d.icons) } }) }
        };
        // Checked again inside the page: it may have moved on by the time this arrives.
        self.shell.js(id, &format!("if(location.href.startsWith({HOME:?}))show({})", json!({ "lang": self.lang, "os": self.os, "theme": self.data.settings.theme, "color": self.data.settings.color, "version": env!("CARGO_PKG_VERSION"), "data": out })));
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
            // Reloading an error page would only show the error again, and a sleeping tab has no page.
            Ask::Nav(id, Nav::Reload) if self.tabs.iter().any(|t| t.id == id && (t.asleep || t.playing_dead)) => {
                let t = self.tab(id).unwrap();
                t.agent_at = Some(Instant::now());
                let url = t.url.clone();
                self.navs.push((id, tx, is_site(&url)));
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
/// How long a tab may lie unused before it is put to sleep.
const SLEEP: Duration = Duration::from_secs(300);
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
