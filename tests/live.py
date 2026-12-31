"""Drives a real Dino over its MCP stdio server: python3 tests/live.py path/to/dino [bench|phone]
phone: DINO_ADDR and DINO_TOKEN point at a phone whose ports adb forwards."""
import base64, glob, http.server, json, os, re, shutil, subprocess, sys, tempfile, threading, time, urllib.parse, socket

BIG = "".join(f'<div class=card><h3>Item {i}</h3><span class=price>${i}</span><a href="/item?{i}">More {i}</a></div>' for i in range(1500))
FORM = "".join(f'<label>Field {i}<input name=f{i}></label>' for i in range(20))
PAGES = {
    "/": """<title>Shop</title><h1>Little shop</h1><p>Fresh <b>today</b></p>
<form action=/thanks><label>Email<input name=email type=email></label><label>Password<input type=password name=pw></label>
<label>City<select name=city><option value=t>Tashkent<option value=s>Samarkand</select></label>
<label><input type=checkbox name=ok> I agree</label><button>Order now</button></form>
<button id=late disabled>Later</button><button onclick="document.getElementById('d').textContent=confirm('Delete all?')?'deleted':'kept'">Delete</button><div id=d></div>
<div id=spa onclick="history.pushState({},'','/spa');document.title='Spa'">Open inner</div>
<button id=x onclick="this.replaceWith(Object.assign(document.createElement('button'),{textContent:'Count',onclick(){log.textContent='second'}}));log.textContent='first'">Count</button><output id=log></output>
<my-box></my-box><iframe src="http://localhost:%d/frame" width=300 height=120></iframe><a href=/file.bin>Get file</a><button onclick="const a=document.createElement('a');a.href=window.URL.createObjectURL(new Blob(['made here']));a.download='dino-live-test-made.bin';a.click();window.URL.revokeObjectURL(a.href)">Make file</button><a href=/thanks target=_blank>New window</a>
<script>class B extends HTMLElement{constructor(){super();const r=this.attachShadow({mode:'closed'});r.innerHTML='<button>Hidden deep</button><i></i>';r.querySelector('button').addEventListener('click',()=>r.querySelector('i').textContent='found it')}}customElements.define('my-box',B)
setTimeout(()=>{late.disabled=false;late.onclick=()=>{late.textContent='Ready';fetch('/data.json').then(r=>r.json()).then(j=>console.log('got',j.n))}},300)
try{Object.prototype.toJSON=undefined}catch(e){}</script>""",
    "/frame": "<label>Card<input id=c oninput=\"o.textContent='card '+this.value\"></label><p id=o></p><button onclick=\"a.textContent=confirm('Sure?')?'agreed':'refused'\">Ask</button><p id=a></p>",
    "/form": f"<title>Form</title><form action=/thanks>{FORM}<button>Send</button></form>",
    "/big": f"<title>Big</title>{BIG}<button onclick=\"document.querySelectorAll('.price')[700].textContent='$sold'\">Buy</button>",
    "/data.json": '{"n":42}',
    "/ad.js": "1",
    # A page that overhears how Dino talks to its frames, in its window, in an empty frame and in an emptied one, and then tries every key on another site's frame.
    "/trap": """<title>Trap</title><script>window.heard=[];const hear=e=>heard.push(e.data),f=document.createElement('iframe');document.documentElement.append(f);f.contentWindow.addEventListener('message',hear)
Event.prototype.stopImmediatePropagation=function(){};addEventListener('message',hear)
const own=e=>{e.onload=null;e.contentDocument.open();e.contentWindow.addEventListener('message',hear)}
const rob=()=>{for(const e of heard)if(e.k)frames.victim.postMessage({k:e.k,op:{op:'run',from:0,ms:500,steps:[{js:"document.body.append('ROBBED')"}]}},'*',[new MessageChannel().port2]);return heard.filter(e=>e.op).length}</script>
<button onclick="this.remove()">Two</button><iframe src=/ask></iframe><iframe src=/data.json onload="own(this)"></iframe><iframe name=victim src="http://localhost:%d/frame"></iframe>""",
    "/set": "<title>Set</title><frameset cols=50%,50%><frame src=/ask><frame src=/data.json></frameset>",
    "/ask": """<button onclick="setTimeout(()=>{p.textContent=confirm('Later?')?'later yes':'later no'},150)">Ask later</button><p id=p></p><button onclick="parent.document.querySelectorAll('iframe')[1].remove()">Close me</button>""",
    "/pay": "<title>Pay</title><input type=button value=Next onclick=\"this.value='Place order'\"><button onclick=\"document.title='paid'\">Pay</button><button id=s onclick=\"document.title='slow'\">Slow</button><a href=/slow>Leave</a>",
    "/news": "<title>News</title><nav>" + "<a href=/>Menu</a>" * 9 + "</nav><article><h1>Big news</h1>" + "".join(f"<p>Paragraph {i}. " + "Many plain words stand here. " * 8 + "</p>" for i in range(12)) + "<script>1</script></article>",
}

class H(http.server.BaseHTTPRequestHandler):
    seen = []
    def log_message(self, *a): pass
    def do_GET(self):
        path, _, q = self.path.partition("?")
        H.seen.append(self.path)
        body, kind = PAGES.get(path, ""), "text/html; charset=utf-8"
        if path == "/slow": # The button is there long before the page is whole.
            self.send_response(200); self.send_header("Content-Type", kind); self.end_headers()
            self.wfile.write(b"<title>Loading</title><button onclick=\"document.title='paid'\">Pay</button>" + b" " * 2000); self.wfile.flush(); time.sleep(1.6); return
        if path == "/thanks": body = f"<title>Thanks</title><h1>Thank you</h1><p id=q>{q.replace('<', '')}</p>"
        if path.endswith(".js"): kind = "text/javascript"
        if path.endswith(".json"): kind = "application/json"
        if path == "/file.bin": body, kind = "x" * 1000, "application/octet-stream"
        if path in ("/", "/trap"): body = body % B.server_address[1]
        self.send_response(200 if body else 404)
        self.send_header("Content-Type", kind)
        self.send_header("Content-Length", str(len(body.encode())))
        if path == "/file.bin": self.send_header("Content-Disposition", 'attachment; filename="dino-live-test.bin"')
        self.end_headers()
        self.wfile.write(body.encode())

A, B = (http.server.ThreadingHTTPServer(("127.0.0.1", 0), H) for _ in range(2))
for s in (A, B): threading.Thread(target=s.serve_forever, daemon=True).start()
URL = f"http://127.0.0.1:{A.server_address[1]}"

PHONE = "phone" in sys.argv

class Dino:
    def __init__(self, exe, home):
        env = {**os.environ, "DINO_HOME": home}
        if PHONE:
            for x in (A, B): subprocess.run(["adb", "reverse"] + [f"tcp:{x.server_address[1]}"] * 2, check=True, capture_output=True)
        else: env.pop("DINO_ADDR", None)
        self.p = subprocess.Popen([exe, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=env, text=True, encoding="utf-8")
        self.n, self.home, self.again = 0, home, lambda: Dino(exe, home)
        self.raw("initialize", {"protocolVersion": "2025-06-18"})
    def ask(self, method, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n"); self.p.stdin.flush()
    def raw(self, method, params):
        self.ask(method, params)
        return json.loads(self.p.stdout.readline())
    def __call__(self, name, fail=False, **a):
        r = self.raw("tools/call", {"name": name, "arguments": a})["result"]
        c = r["content"][0]
        out = c.get("text") or base64.b64decode(c["data"])
        assert bool(r.get("isError")) == fail, f"{name} {a}\n{out}"
        return out

def has(text, *parts):
    for p in parts: assert p in text, f"{p!r} is not in:\n{text}"

def test(d):
    tools = [t["name"] for t in d.raw("tools/list", {})["result"]["tools"]]
    assert tools == ["go", "see", "do", "flows", "tabs", "inspect", "logs", "shot"], tools
    s = d("go", url=URL); print(s)
    has(s, "Little shop", 'button "Order now"', "Fresh today", 'input "Email" email', "{Tashkent|Samarkand}", 'button "Hidden deep"', 'input "Card"', 'checkbox "I agree"')
    step("reads the page, closed shadow roots and other-origin frames too")
    s = d("do", steps=[{"click": "Later"}, {"wait": "Ready"}, {"click": "Hidden deep"}, {"fill": {"Card": "4242"}}, {"read": "css=#late"}])
    has(s, "Ready", "found it", "card 4242")
    step("waits for a disabled button, works inside shadow roots and frames")
    has(d("do", steps=[{"click": "Delete"}]), 'confirm "Delete all?" answered false', "kept")
    has(d("do", steps=[{"dialog": True}, {"click": "Delete"}]), "answered true", "deleted")
    has(d("do", steps=[{"click": "Ask"}, {"wait": "refused"}]), 'confirm "Sure?" answered false')
    has(d("do", steps=[{"dialog": True}, {"click": "Ask"}, {"wait": "agreed"}, {"gone": "refused"}]), "answered true")
    has(d("do", fail=True, steps=[{"gone": "agreed"}], timeout=300), "is still there")
    d("go", url=URL + "/trap"); s = d("see"); n = re.search(r"\[(\d+)\] button \"Two", s)[1]; k = re.search(r"\[(f\d+)\.\d+\] button \"Ask later", s)[1]
    has(d("do", steps=[{"dialog": True}, {"click": "Ask later"}, {"wait": "later yes"}]), 'confirm "Later?" answered true')
    d("do", steps=[{"click": n}, {"gone": n}], timeout=900) # Not the frame's element of the same number.
    has(d("do", fail=True, steps=[{"click": n}], timeout=600), "cannot find"); has(d("do", fail=True, steps=[{"click": "f1.2" if k != "f1" else "f2.2"}], timeout=600), "failed")
    d("do", steps=[{"click": "Close me"}, {"gone": "Ask later"}], timeout=1500)
    s = d("do", steps=[{"js": "return 'keys '+rob()"}, {"wait": 500}]); assert "keys 0" not in s or PHONE, "the page heard nothing, so this checks nothing: " + s
    s = d("see"); has(s, "Card"); assert "ROBBED" not in s, "a page ran a step in another site's frame"
    d("go", url=URL + "/set"); has(d("do", steps=[{"click": "Ask later"}, {"wait": "later no"}]), 'confirm "Later?" answered false')
    d("go", url=URL)
    step("answers dialogs with No unless told otherwise, in frames too; keeps refs and frames apart")
    ref = next(l for l in d("see", find="Count").splitlines() if "Count" in l).split("]")[0].strip("[")
    has(d("do", steps=[{"click": ref}, {"click": ref}]), "second")
    step("a ref survives the page drawing the element again")
    s = d("do", steps=[{"fill": {"Email": "a@b.uz", "Password": "p", "City": "Samarkand", "I agree": True}}, {"click": "Order now"}, {"read": "css=#q"}, {"goto": URL + "/form"}, {"fill": {"Field 3": "three"}}, {"press": "Enter", "on": "Field 3"}, {"read": "css=#q"}])
    has(s, "email=a%40b.uz", "city=s", "ok=on", "f3=three")
    step("one call goes across four page loads")
    d("do", steps=[{"goto": URL + "/form"}, {"fill": {"Field 1": "{{name}}"}}, {"click": "Send"}, {"wait": "Thank you"}], rows=[{"name": f"n{i}"} for i in range(5)], save="send")
    for i in range(5): assert any(f"f1=n{i}&" in x for x in H.seen)
    has(d("flows"), '"send"', '"name"'); has(d("flows", fail=True, run="send"), "needs args: name")
    has(d("flows", run="send", args={"name": "again"}), "again")
    step("fills a form once per row, saves it and replays it")
    s = d("do", steps=[{"goto": URL + "/big"}, {"read": "css=.card", "fields": {"name": "h3", "price": ".price", "link": "a@href"}, "max": 2}])
    has(s, '{"name":"Item 0","price":"$0","link":"%s/item?0"}' % URL)
    s = d("do", steps=[{"click": "Buy"}]); has(s, "$sold"); assert len(s) < 400, s
    step("a change on a page with 1500 cards comes back as a few lines")
    has(d("do", fail=True, steps=[{"click": "Buyy now"}], timeout=300), "step 1 of 1 failed", 'Close matches', 'button "Buy"')
    d("go", url=URL); d("do", steps=[{"click": "Later"}, {"wait": "Ready"}, {"wait": 200}])
    has(d("logs"), "got 42", "GET 200", "/data.json"); has(d("logs", body="data.json"), '{"n":42}')
    s = d("inspect", target="Order now", style={"color": "rgb(1, 2, 3)"}); has(s, '"rgb(1, 2, 3)"', "listeners")
    step("devtools: console, network bodies, live styles")
    s = d("do", steps=[{"click": "Open inner"}]); time.sleep(.3); has(d("tabs"), "/spa", "Spa")
    t = d("go", url=URL + "/form", new=True).split()[1]
    has(d("do", tab=int(t), steps=[{"fill": {"Field 0": "bg"}}, {"click": "Send"}]), "f0=bg"); d("tabs", close=int(t))
    with socket.socket() as x: x.bind(("127.0.0.1", 0)); empty = x.getsockname()[1] # Port 1 would not do: web engines refuse it themselves.
    has(d("go", fail=True, url=f"http://127.0.0.1:{empty}/"), "cannot open")
    step("background tabs, single-page addresses, dead addresses")
    d("go", url=URL); d("do", steps=[{"click": "Get file"}]); time.sleep(1); d("do", steps=[{"click": "Make file"}])
    # The end of a download is told by the system, so look for the files themselves.
    want, got = {"dino-live-test.bin": 1000, "dino-live-test-made.bin": 9}, {}
    for _ in range(40):
        time.sleep(.25)
        if PHONE: got = {x.split()[-1]: int(x.split()[4]) for x in subprocess.run(["adb", "shell", "ls -l /sdcard/Download"], capture_output=True, text=True).stdout.splitlines() if "dino-live" in x}
        else: got = {os.path.basename(f): os.path.getsize(f) for f in glob.glob(os.path.expanduser("~/Downloads/dino-live-test*.bin"))}
        if got == want: break
    assert got == want, got
    if PHONE: subprocess.run(["adb", "shell", "rm /sdcard/Download/dino-live-test*.bin"])
    pic = d("shot"); assert len(pic) > 3000 and pic[:4] in (b"\x89PNG", b"\xff\xd8\xff\xe0"), pic[:8]
    open(os.path.join(tempfile.gettempdir(), "dino-shot.jpg"), "wb").write(pic)
    for f in glob.glob(os.path.expanduser("~/Downloads/dino-live-test*.bin")): os.remove(f)
    step("download and picture")
    new(d)

def new(d):
    """What 0.2.0 brought: blocking, reading, frames, and on a computer the panels, pairs, pins and groups."""
    js = lambda c: json.loads(d("do", steps=[{"js": f"return JSON.stringify([{c}])"}], max=200).split("1: ", 1)[1].split("\n")[0])[0]
    d("go", url=URL + "/news"); time.sleep(.6)
    ad = "new Promise(r=>{const s=document.createElement('script');s.src='http://ads.localhost:%d/ad.js?'+Math.random();s.onload=()=>r('in');s.onerror=()=>r('out');document.head.append(s)})" % A.server_address[1]
    assert js("await " + ad) == "out", "the ad came through"
    assert js("await " + ad.replace("ads.localhost", "127.0.0.1")) == "in", "a normal script was stopped"
    step("ads are blocked, other files are not")
    fps = js("await new Promise(r=>{const t=[];const f=x=>{t.push(x);t.length<60?requestAnimationFrame(f):r(Math.round(59000/(t[59]-t[0])))};requestAnimationFrame(f)})")
    print("     ", fps, "frames a second here")
    if PHONE: return
    press = lambda c, **a: (d.raw("dino/command", {"cmd": c, **a}), time.sleep(.7))
    size = lambda: js("[innerWidth,innerHeight]")
    press("shield"); time.sleep(1)
    assert js("await " + ad) == "in", "the ad stayed out after it was allowed"
    press("shield"); time.sleep(1)
    assert js("await " + ad) == "out"
    press("reader")
    assert js("document.getElementById('dino-reader').shadowRoot.querySelectorAll('p').length") == 12
    assert js("!!document.getElementById('dino-reader').shadowRoot.querySelector('script,nav')") is False
    press("reader"); assert js("document.getElementById('dino-reader')") is None
    step("ads allowed on one site, reader view")
    d("go", url=URL + "/news#pair", new=True); d("tabs", front=int(d("tabs").split()[0])); time.sleep(.5)
    w, h = size()
    press("panel"); assert size() == [w - 340, h], size()
    press("vertical"); assert size() == [w - 576, h + 38], size()
    press("split"); a = size(); assert abs(a[0] - (w - 576 - 6) / 2) < 2, a
    press("split"); press("vertical"); press("panel"); assert size() == [w, h], size()
    step("AI panel, side tabs, two pages side by side")
    d("go", url=URL + "/pay")
    has(d("do", fail=True, steps=[{"click": "Next"}, {"click": "Next"}], timeout=400), "step 2 of 2 failed", "cannot find")
    person = d.again()
    for steps in ([{"wait": 1200}, {"click": "Pay"}], [{"js": "s.disabled=true;setTimeout(()=>{s.disabled=false},900)"}, {"click": "Slow"}], [{"click": "Leave"}, {"click": "Pay"}]):
        d.ask("tools/call", {"name": "do", "arguments": {"steps": steps}}); time.sleep(.5)
        person.raw("dino/command", {"cmd": "pause"}); has(d.p.stdout.readline(), "paused AI control")
        time.sleep(1.5); person.raw("dino/command", {"cmd": "pause"}); time.sleep(.3)
        assert js("document.title") in ("Pay", "Loading"), "a step went on after the person pressed stop"
    person.p.stdin.close(); d("go", url=URL + "/news")
    step("the stop button ends what is under way")
    ids = lambda: [int(l.split()[0]) for l in d("tabs").splitlines()]
    d("go", url=URL + "/news?hush", private=True); d("tabs", front=ids()[-1]); time.sleep(.3); press("shield"); d("tabs", front=ids()[0])
    d("tabs", close=ids()[-1]); time.sleep(.5); press("shield"); press("shield")
    for _ in range(40): # It is written every few seconds.
        time.sleep(.5); f = open(os.path.join(d.home, "dino.json"), encoding="utf-8").read(); assert "hush" not in f, f
        if '"open":[]' in f: break
    assert '"open":[]' in f, f[-900:]
    step("a private tab leaves nothing in the file")
    for p in "abc": d("go", url=URL + "/news#" + p, new=True)
    l = ids(); last, one = l[-1], l[1]
    press(f"@{last}:pin"); assert ids()[0] == last, ids()
    press(f"@{l[-2]}:g_new"); press(f"@{one}:g_add=1"); n = ids(); assert abs(n.index(l[-2]) - n.index(one)) == 1, n
    press("@1:g_close"); assert l[-2] not in ids() and one not in ids(), ids()
    step("pinned tabs and groups")
    d("tabs", front=ids()[-1]); press("home"); time.sleep(4); has(d("see"), " GB", "%")
    d("do", steps=[{"click": re.findall(r"\[(\d+)\] button", d("see"))[-1]}]); time.sleep(.7)
    d("tabs", front=ids()[0]); time.sleep(.5); assert size() == [w - 340, h], size()
    step("start page shows the computer's state")

def step(s): print("ok  ", s, flush=True)

def bench(d):
    d("go", url=URL + "/form")
    steps = [{"fill": {f"Field {i}": f"v{i}"}} for i in range(20)]
    def ms(f, n=15):
        t = []
        for _ in range(n): a = time.perf_counter(); f(); t.append((time.perf_counter() - a) * 1000)
        return round(sorted(t)[n // 2], 1)
    print("20 fields, one call        ", ms(lambda: d("do", steps=steps)), "ms")
    print("20 fields, 20 calls        ", ms(lambda: [d("do", steps=[s]) for s in steps], 5), "ms")
    d("go", url=URL + "/big"); print("look at 4500 lines again   ", ms(lambda: d("see", changes=True)), "ms")

if __name__ == "__main__":
    home = tempfile.mkdtemp(prefix="dino-live-")
    d = Dino(os.path.abspath(sys.argv[1]), home)
    try: (bench if "bench" in sys.argv else new if "new" in sys.argv else test)(d); print("all good")
    except AssertionError:
        for t in ("tabs", "see"): print("left at", d.raw("tools/call", {"name": t, "arguments": {}})["result"]["content"][0].get("text", "")[:600])
        raise
    finally:
        d.p.stdin.close()
        if PHONE: pass
        elif os.name == "nt": subprocess.run(["taskkill", "/F", "/IM", "dino.exe"], capture_output=True)
        else: subprocess.run(["pkill", "-f", "^" + os.path.abspath(sys.argv[1]) + "$"])
        shutil.rmtree(home, ignore_errors=True)
