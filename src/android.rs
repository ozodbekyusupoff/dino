//! The phone's side of the shell: Java holds the views, everything it hears goes through one queue to the UI thread.
use crate::{Browser, Msg, Nav, Shell, store::Data};
use jni::{JNIEnv, JavaVM, objects::{GlobalRef, JByteArray, JClass, JObject, JObjectArray, JString, JValue}, sys::{jint, jlong, jobjectArray}};
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, sync::{Arc, Mutex, OnceLock}};

static VM: OnceLock<JavaVM> = OnceLock::new();
static MAIN: Mutex<Option<GlobalRef>> = Mutex::new(None);
static QUEUE: Mutex<VecDeque<Msg>> = Mutex::new(VecDeque::new());
thread_local! { static BROWSER: RefCell<Option<Browser<Phone>>> = const { RefCell::new(None) }; }

fn call(name: &str, sig: &str, args: &[JValue]) -> Option<jni::objects::JValueOwned<'static>> {
    let main = MAIN.lock().unwrap().clone()?;
    let mut env = VM.get()?.attach_current_thread().ok()?;
    let r = env.call_method(&main, name, sig, args);
    if env.exception_check().unwrap_or(false) { let _ = env.exception_describe(); let _ = env.exception_clear(); return None }
    // Only numbers and nothing are returned as they are; text goes through `text`.
    r.ok().map(|v| match v { jni::objects::JValueGen::Int(i) => jni::objects::JValueGen::Int(i), _ => jni::objects::JValueGen::Void })
}
fn with<R>(f: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<R>) -> Option<R> {
    let main = MAIN.lock().unwrap().clone()?;
    let mut env = VM.get()?.attach_current_thread().ok()?;
    let mut frame = None;
    let _ = env.with_local_frame(16, |e| -> jni::errors::Result<()> { frame = Some(f(e, &main)); Ok(()) });
    if env.exception_check().unwrap_or(false) { let _ = env.exception_describe(); let _ = env.exception_clear(); }
    frame?.ok()
}
fn post(m: Msg) { QUEUE.lock().unwrap().push_back(m); call("wake", "()V", &[]); }
/// Calls a method that takes a number and texts.
fn say(name: &str, n: Option<i32>, texts: &[&str]) {
    with(|e, m| {
        let s: Vec<JString> = texts.iter().map(|t| e.new_string(t)).collect::<Result<_, _>>()?;
        let mut a: Vec<JValue> = n.iter().map(|n| JValue::Int(*n)).collect();
        a.extend(s.iter().map(|s| JValue::Object(s)));
        let sig = format!("({}{})V", if n.is_some() { "I" } else { "" }, "Ljava/lang/String;".repeat(texts.len()));
        e.call_method(m, name, sig, &a).map(|_| ())
    });
}

struct Phone;
impl Shell for Phone {
    fn open(&mut self, tab: u32, url: &str, private: bool, agent: &str) { say("open", Some(if private { -(tab as i32) } else { tab as i32 }), &[url, &format!("{agent}{}", include_str!("../ui/save.js"))]) }
    fn close(&mut self, tab: u32) { say("close", Some(tab as i32), &[]) }
    fn shield(&self, tab: u32, on: bool) { say("shield", Some(tab as i32), &[if on { "1" } else { "" }]) }
    fn sys(&self) -> serde_json::Value { with(|e, m| { let o = e.call_method(m, "sys", "()Ljava/lang/String;", &[])?.l()?; Ok(String::from(e.get_string(&JString::from(o))?)) }).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    fn pick(&self, items: &[(String, String)]) { say("menu", None, &[&items.iter().filter(|x| !x.0.is_empty()).map(|(k, l)| format!("{k}\t{l}")).collect::<Vec<_>>().join("\n")]) }
    fn front(&mut self, tab: u32, _: Option<(u32, u32)>, awake: &[u32]) { say("front", Some(tab as i32), &[&format!(",{},", awake.iter().map(u32::to_string).collect::<Vec<_>>().join(","))]) }
    fn load(&mut self, tab: u32, url: &str) { say("load", Some(tab as i32), &[url]) }
    fn nav(&mut self, tab: u32, nav: Nav) { say("nav", Some(tab as i32), &[match nav { Nav::Back => "back", Nav::Forward => "forward", Nav::Reload => "reload", Nav::Stop => "stop" }]) }
    fn can(&self, tab: u32) -> (bool, bool) { let n = call("can", "(I)I", &[JValue::Int(tab as i32)]).and_then(|v| v.i().ok()).unwrap_or(0); (n & 1 > 0, n & 2 > 0) }
    fn url(&self, tab: u32) -> Option<String> { with(|e, m| { let o = e.call_method(m, "url", "(I)Ljava/lang/String;", &[JValue::Int(tab as i32)])?.l()?; if o.is_null() { return Ok(None) } Ok(Some(e.get_string(&JString::from(o))?.into())) }).flatten() }
    fn js(&self, tab: u32, code: &str) { say("js", Some(tab as i32), &[code]) }
    fn bar(&self, code: &str) { say("bar", None, &[code]) }
    fn grow(&mut self, h: u32) { say("grow", Some(h as i32), &[]) }
    fn focus(&self, bar: bool) { say("focus", Some(bar as i32), &[]) }
    fn zoom(&self, tab: u32, z: f64) { say("zoom", Some(tab as i32), &[&((z * 100.0) as i32).to_string()]) }
    fn print(&self, tab: u32) { say("print", Some(tab as i32), &[]) }
    fn devtools(&self, _: u32) {}
    fn shot(&self, tab: u32, id: u64) { say("shot", Some(tab as i32), &[&id.to_string()]) }
    fn title(&self, _: &str) {}
    fn theme(&self, name: &str) { say("theme", None, &[name]) }
    fn menu(&self, label: &dyn Fn(&str) -> String, popup: bool) {
        if !popup { return }
        let l: Vec<String> = ["forward", "reload", "bookmark", "new", "private", "find", "history", "bookmarks", "downloads", "flows", "record", "panel", "reader", "shield", "print", "others", "settings"].iter().map(|k| format!("{k}\t{}", label(k))).collect();
        say("menu", None, &[&l.join("\n")])
    }
    fn clear(&self) { say("clear", None, &[]) }
    fn system(&self, what: &str, reveal: bool) { say("system", Some(reveal as i32), &[what]) }
    fn quit(&mut self) {}
}

fn text(e: &mut JNIEnv, s: &JString) -> String { if s.is_null() { String::new() } else { e.get_string(s).map(Into::into).unwrap_or_default() } }

#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_start(mut e: JNIEnv, _: JClass, main: JObject, dir: JString, url: JString) {
    if let Ok(vm) = e.get_java_vm() { let _ = VM.set(vm); }
    *MAIN.lock().unwrap() = e.new_global_ref(main).ok();
    let dir = PathBuf::from(text(&mut e, &dir));
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| crate::mcp::serve(Arc::new(post), &dir, 7733));
    let u = text(&mut e, &url);
    let mut b = Browser::new(Phone, Data::load(&dir), "android");
    b.start(&if u.is_empty() { vec![] } else { vec![u] });
    BROWSER.with(|x| *x.borrow_mut() = Some(b));
}
#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_run(_: JNIEnv, _: JClass) {
    loop {
        let Some(m) = QUEUE.lock().unwrap().pop_front() else { return };
        BROWSER.with(|b| if let Some(b) = &mut *b.borrow_mut() { b.on(m) });
    }
}
#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_post(mut e: JNIEnv, _: JClass, kind: JString, tab: jint, a: JString, b: JString) {
    let (k, a, b, t) = (text(&mut e, &kind), text(&mut e, &a), text(&mut e, &b), tab as u32);
    post(match k.as_str() {
        "bar" => Msg::Bar(a), "page" => Msg::Page(t, a, b), "started" => Msg::Started(t, a), "finished" => Msg::Finished(t), "title" => Msg::Title(t, a),
        "failed" => Msg::Failed(t, a, b), "newtab" => Msg::NewTab(t, a), "outside" => Msg::Outside(t, a), "download" => Msg::Download(t, a, b.into()),
        "downloaded" => Msg::Downloaded(a, Some(b.into()), t == 1), "external" => Msg::External(a), "tick" => Msg::Tick, "save" => Msg::Save, _ => Msg::Command(a),
    });
}
#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_shotDone(e: JNIEnv, _: JClass, id: jlong, jpg: JByteArray) {
    post(Msg::Shot(id as u64, if jpg.is_null() { Err("no picture".into()) } else { e.convert_byte_array(jpg).map(|b| (b, "image/jpeg")).map_err(|e| e.to_string()) }));
}
#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_blocks(mut e: JNIEnv, _: JClass, url: JString, page: JString) -> jni::sys::jboolean {
    let (u, p) = (text(&mut e, &url), text(&mut e, &page));
    crate::shield::blocks(&u, &p) as _
}
/// A built-in file as {type, base64-free bytes}: element 0 is the type, element 1 the content.
#[unsafe(no_mangle)]
extern "system" fn Java_uz_dino_browser_Main_asset(mut e: JNIEnv, _: JClass, path: JString) -> jobjectArray {
    let p = text(&mut e, &path);
    let (kind, body) = crate::asset(&p);
    (|| -> jni::errors::Result<JObjectArray> {
        let a = e.new_object_array(3, "java/lang/Object", JObject::null())?;
        let (k, c, b) = (e.new_string(kind)?, e.new_string(crate::CSP)?, e.byte_array_from_slice(body)?);
        e.set_object_array_element(&a, 0, k)?;
        e.set_object_array_element(&a, 1, c)?;
        e.set_object_array_element(&a, 2, b)?;
        Ok(a)
    })().map_or(std::ptr::null_mut(), |a| a.into_raw())
}
