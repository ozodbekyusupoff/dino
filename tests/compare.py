"""The same 20-field form over MCP in Dino and in Playwright MCP (Chrome, headless): python3 tests/compare.py path/to/dino"""
import json, os, re, subprocess, sys, tempfile, time
import live

class Other(live.Dino):
    def __init__(self):
        self.p = subprocess.Popen(["npx", "-y", "@playwright/mcp@latest", "--headless", "--isolated"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8")
        self.n = 0
        print(self.raw("initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "bench", "version": "1"}})["result"]["serverInfo"])
        self.p.stdin.write('{"jsonrpc":"2.0","method":"notifications/initialized"}\n'); self.p.stdin.flush()

    def raw(self, method, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n"); self.p.stdin.flush()
        while True: # It also sends notifications.
            r = json.loads(self.p.stdout.readline())
            if r.get("id") == self.n and "method" not in r: break
        assert "result" in r, r
        return r

def ms(f, n=11):
    t = []
    for _ in range(n): a = time.perf_counter(); f(); t.append((time.perf_counter() - a) * 1000)
    return round(sorted(t)[n // 2], 1)

def row(name, a, b, out): print(f"{name:34} {a:>8} ms {b:>8} ms   answer {len(out[0]):>7} / {len(out[1]):>7} characters", flush=True)

d, o, out = live.Dino(os.path.abspath(sys.argv[1]), tempfile.mkdtemp(prefix="dino-cmp-")), Other(), ["", ""]
def keep(i, v): out[i] = v
try:
    d("go", url=live.URL + "/form"); o("browser_navigate", url=live.URL + "/form")
    snap = o("browser_snapshot"); refs = dict(re.findall(r'textbox "(Field \d+)".*?\[ref=(\w+)\]', snap)); assert len(refs) >= 20, snap[:900]
    steps = [{"fill": {f"Field {i}": f"v{i}"}} for i in range(20)]
    fields = [{"name": f"Field {i}", "element": f"Field {i}", "type": "textbox", "ref": refs[f"Field {i}"], "target": refs[f"Field {i}"], "value": f"v{i}"} for i in range(20)]
    row("20 fields, one call", ms(lambda: keep(0, d("do", steps=steps))), ms(lambda: keep(1, o("browser_fill_form", fields=fields))), out)
    row("20 fields, one call each", ms(lambda: [keep(0, d("do", steps=[s])) for s in steps], 5), ms(lambda: [keep(1, o("browser_fill_form", fields=[f])) for f in fields], 5), out)
    d("go", url=live.URL + "/big"); o("browser_navigate", url=live.URL + "/big"); 
    row("look at a page of 1500 cards again", ms(lambda: keep(0, d("see", changes=True))), ms(lambda: keep(1, o("browser_snapshot"))), out)
finally:
    o.p.terminate(); d.p.stdin.close(); subprocess.run(["pkill", "-f", "^" + os.path.abspath(sys.argv[1]) + "$"])
