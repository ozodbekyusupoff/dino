// Runs in every document before the page's own scripts. Idle until an AI, a flow or the recorder asks for something.
// N signs every message to the browser, NAME is the only door in, FK is the key frames use between themselves.
(function (N, NAME, FK, KEYS) {
  'use strict'
  const W = window; let D = document
  if (Object.getOwnPropertyDescriptor(W, NAME)) return
  // Pages may replace any of these later, so keep our own.
  const apply = Reflect.apply, S = JSON.stringify, top = W === W.top
  const later = W.setTimeout.bind(W), clear = W.clearTimeout.bind(W), now = () => performance.now()
  // A task without the 4 ms floor browsers put under repeated setTimeout(0).
  const pipe = new MessageChannel(), turns = []; pipe.port1.onmessage = () => turns.shift()?.()
  const turn = () => new Promise(r => { turns.push(r); pipe.port2.postMessage(0) })
  const door = (W.webkit && W.webkit.messageHandlers && W.webkit.messageHandlers.ipc) || (W.chrome && W.chrome.webview) || W.ipc
  const knock = door && door.postMessage
  // N is joined by hand: JSON.stringify would hand it to a page's toJSON.
  const post = o => { if (top && knock) apply(knock, door, ['{"n":"' + N + '",' + S(o).slice(1)]) }
  const clip = (s, n) => (s = String(s == null ? '' : s).replace(/\s+/g, ' ').trim()).length > n ? s.slice(0, n - 1) + '…' : s

  // ---------- what the page does: listeners, shadow roots, console, network ----------
  const heard = new WeakMap(), roots = new WeakMap(), logs = [], net = []
  let flying = 0, busy = 0, say = null, held = false // held: a run of the page above, for its frames.
  const add = EventTarget.prototype.addEventListener
  const listen = (t, e, f) => apply(add, t, [e, f, true])
  EventTarget.prototype.addEventListener = function addEventListener(type, fn, opt) {
    if (fn && this instanceof Element) {
      let s = heard.get(this)
      if (!s) heard.set(this, s = new Set())
      s.add(String(type))
      if (live) dirty(this)
    }
    return apply(add, this, arguments)
  }
  const shadow = Element.prototype.attachShadow
  Element.prototype.attachShadow = function attachShadow() {
    const r = apply(shadow, this, arguments)
    roots.set(this, r)
    if (live) dirty(this)
    return r
  }
  const keep = (list, x, n) => { list.push(x); if (list.length > n) list.shift() }
  const show = x => { try { return typeof x === 'string' ? x : x instanceof Error ? x.stack || x.message : S(x) || String(x) } catch { return String(x) } }
  for (const k of ['log', 'info', 'warn', 'error', 'debug']) {
    const f = console[k]
    console[k] = function () { keep(logs, k + ': ' + clip([].map.call(arguments, show).join(' '), 500), 200); return apply(f, console, arguments) }
  }
  listen(W, 'error', e => { if (e.message) keep(logs, `error: ${e.message} (${e.filename}:${e.lineno})`, 200) })
  listen(W, 'unhandledrejection', e => keep(logs, 'error: ' + clip(show(e.reason), 500), 200))
  const seen = (method, url) => {
    const r = { method, url: String(url), status: 0, ms: 0, body: null, at: now() }
    keep(net, r, 100); flying++
    return (status, body) => { if (r.ms) return; r.status = status; r.ms = Math.round(now() - r.at) || 1; r.body = body || null; flying--; ring() }
  }
  const small = t => /json|text|xml/.test(t || '')
  const pull = W.fetch
  if (pull) W.fetch = function fetch(a, b) {
    const p = apply(pull, this, arguments)
    const end = seen((b && b.method) || (a && a.method) || 'GET', (a && a.url) || a)
    p.then(r => { let c = null; try { if (small(r.headers.get('content-type'))) c = r.clone() } catch {} end(r.status, c && (() => c.text())) }, () => end(-1))
    return p
  }
  const xo = XMLHttpRequest.prototype.open, xs = XMLHttpRequest.prototype.send, xm = new WeakMap()
  XMLHttpRequest.prototype.open = function open(m, u) { xm.set(this, [m, u]); return apply(xo, this, arguments) }
  XMLHttpRequest.prototype.send = function send() {
    const end = seen(...(xm.get(this) || ['GET', '']))
    apply(add, this, ['loadend', () => end(this.status || -1, () => { try { return this.responseType === '' || this.responseType === 'text' ? this.responseText : S(this.response) } catch { return '' } })])
    return apply(xs, this, arguments)
  }
  // A dialog would freeze the page while a batch runs, so it is answered (No, unless a step said otherwise) and reported.
  let asked = []
  for (const k of ['alert', 'confirm', 'prompt']) {
    const f = W[k]
    W[k] = function (m, d) {
      if (!busy && !held) return apply(f, W, arguments)
      const a = k === 'alert' ? undefined : k === 'confirm' ? !!say : say == null || say === false ? null : say === true ? String(d || '') : String(say)
      told(`${k} "${clip(m, 200)}"${k === 'alert' ? '' : ' answered ' + S(a)}`)
      return a
    }
  }

  // ---------- living index: every node remembers its lines, a change forgets only the path above it ----------
  let live = false, next = 1, last = new Map(), moved = 0
  const memo = new WeakMap(), ids = new WeakMap(), els = new Map(), marks = new Map(), wake = new Set(), watched = new WeakSet()
  const ring = () => { for (const f of [...wake]) f() }
  let seenList = null, seenAt = 0, byName = null
  const dirty = n => { seenList = byName = null; for (let p = n; p; p = p.assignedSlot || p.parentNode || p.host) memo.delete(p) }
  const eat = rs => { if (rs.length) { moved = now(); for (const r of rs) dirty(r.target) } }
  const mo = new MutationObserver(rs => { eat(rs); ring() })
  const watch = r => {
    if (watched.has(r)) return
    watched.add(r)
    mo.observe(r, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['role', 'aria-label', 'aria-labelledby', 'href', 'type', 'title', 'alt', 'value', 'contenteditable', 'onclick', 'class', 'style', 'hidden', 'disabled', 'open'] })
  }
  const start = () => { if (!live) { live = true; watch(D) } }
  const idOf = el => {
    let i = ids.get(el)
    if (!i) { ids.set(el, i = next++); els.set(i, new WeakRef(el)) }
    return i
  }
  const SKIP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'HEAD', 'META', 'LINK', 'svg', 'CANVAS', 'OBJECT'])
  const INLINE = new Set(['SPAN', 'B', 'I', 'EM', 'STRONG', 'SMALL', 'CODE', 'ABBR', 'SUB', 'SUP', 'MARK', 'TIME', 'FONT', 'U', 'S', 'DEL', 'INS', 'BDI', 'CITE', 'Q', 'KBD', 'LABEL', 'SLOT', 'WBR'])
  const ROLES = new Set(['button', 'link', 'checkbox', 'radio', 'switch', 'tab', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'option', 'combobox', 'textbox', 'searchbox', 'slider', 'spinbutton', 'treeitem'])
  const visible = el => el.checkVisibility ? el.checkVisibility({ visibilityProperty: true }) : el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden'
  const clicks = s => s && (s.has('click') || s.has('mousedown') || s.has('pointerdown') || s.has('pointerup'))
  // Real handlers, also the ones React and Vue keep on the node instead of the listener list.
  const handler = el => {
    if (el.onclick || clicks(heard.get(el))) return true
    for (const k of Object.keys(el)) {
      if (k.startsWith('__reactProps$')) { const p = el[k]; return !!(p && (p.onClick || p.onMouseDown || p.onPointerDown)) }
      if (k === '_vei' || k.startsWith('Symbol(_vei')) return !!(el[k] && el[k].onClick)
    }
    return false
  }
  const inputRole = el => ({ checkbox: 'checkbox', radio: 'radio', submit: 'button', button: 'button', reset: 'button', image: 'button', file: 'file', range: 'slider', hidden: '' })[el.type] ?? 'input'
  const roleOf = el => {
    const r = el.getAttribute('role')
    switch (el.tagName) {
      case 'INPUT': return inputRole(el)
      case 'TEXTAREA': return 'input'
      case 'SELECT': return 'select'
      case 'BUTTON': case 'SUMMARY': return r && ROLES.has(r) ? r : 'button'
      case 'A': if (el.hasAttribute('href')) return r && ROLES.has(r) ? r : 'link'
    }
    if (r && ROLES.has(r)) return r === 'textbox' || r === 'searchbox' ? 'input' : r
    if (el.isContentEditable && !(el.parentElement && el.parentElement.isContentEditable)) return 'input'
    return ''
  }
  const textOf = el => clip(el.innerText ?? el.textContent, 90)
  const labelText = (l, el) => {
    if (!l.contains(el)) return textOf(l)
    const w = D.createTreeWalker(l, 4)
    let t = ''
    while (w.nextNode()) if (!el.contains(w.currentNode)) t += w.currentNode.data + ' '
    return clip(t, 90)
  }
  const nameOf = el => {
    const a = el.getAttribute('aria-label')
    if (a && a.trim()) return clip(a, 90)
    const by = el.getAttribute('aria-labelledby')
    if (by) { const t = clip(by.split(/\s+/).map(i => { const e = el.getRootNode().getElementById?.(i); return e ? e.textContent : '' }).join(' '), 90); if (t) return t }
    if ('labels' in el || el.tagName === 'INPUT') {
      if (inputRole(el) === 'button' && el.tagName === 'INPUT') return clip(el.value || el.alt || el.type, 90)
      const l = el.labels && el.labels[0]
      const t = (l && labelText(l, el)) || el.placeholder || el.title
      if (t) return clip(t, 90)
      if (el.tagName !== 'BUTTON') return clip(el.name || el.id, 90)
    }
    const t = textOf(el)
    if (t) return t
    const g = el.querySelector('img[alt],[aria-label],svg title,[title]')
    return clip(el.title || (g && (g.alt || g.getAttribute('aria-label') || g.getAttribute('title') || g.textContent)) || el.id || (el.getAttribute('href') || '').split(/[?#]/)[0].split('/').pop(), 90)
  }
  const join = (list, sep) => {
    const out = []
    let run = null
    for (const e of list) {
      if (!e.raw) { run = null; out.push(e); continue }
      if (run) run.s += sep + e.s
      else out.push(run = { el: e.el, s: e.s, raw: true })
    }
    return out
  }
  function scan(n) {
    if (n.nodeType === 3) { const s = n.data.trim(); return s && !/^[|·•,.:;()[\]\-–—/\\«»‹›]{1,2}$/.test(s) ? [{ el: n.parentElement, s: s.replace(/\s+/g, ' '), raw: true }] : [] }
    if (n.nodeType !== 1 && n.nodeType !== 11) return []
    let m = memo.get(n)
    if (m) return m
    m = []
    const tag = n.tagName
    if (n.nodeType === 1) {
      if (SKIP.has(tag)) return m
      if (tag === 'IFRAME' || tag === 'FRAME') { memo.set(n, m = [{ el: n, role: 'frame' }]); return m }
      const role = roleOf(n)
      if (role) { memo.set(n, m = [{ el: n, role }]); return m }
      if (tag === 'LABEL' && n.control) {
        const r = inputRole(n.control)
        // A styled checkbox hides the real one; the label stands in for it. Other label text is already the field's name.
        m = (r === 'checkbox' || r === 'radio' || r === 'file') && !visible(n.control) && !n.contains(n.control) ? [{ el: n.control, role: r, at: n }] : [...n.children].flatMap(scan).filter(e => !e.raw)
        for (const e of m) if (e.el === n.control && !visible(n.control)) e.at = n
        memo.set(n, m)
        return m
      }
      if (tag === 'IMG') { if (n.alt) m = [{ el: n, s: 'image: ' + clip(n.alt, 90) }]; memo.set(n, m); return m }
    }
    const root = n.nodeType === 1 && (roots.get(n) || n.shadowRoot)
    if (root) watch(root)
    const given = tag === 'SLOT' ? n.assignedNodes() : []
    for (const c of given.length ? given : (root || n).childNodes) for (const e of scan(c)) m.push(e)
    if (n.nodeType === 1) {
      if (!m.some(e => e.role) && handler(n) && n !== D.body && n !== D.documentElement) { const s = nameOf(n); if (s && (n.textContent || '').length < 300) m = [{ el: n, role: 'click' }] }
      if (!INLINE.has(tag)) {
        m = join(m, tag === 'TR' ? ' | ' : ' ')
        const h = /^H[1-6]$/.test(tag) ? '#'.repeat(+tag[1]) + ' ' : tag === 'LI' ? '- ' : ''
        // A row of plain cells stays one line, so its cells are left open for it to join.
        if (tag !== 'TD' && tag !== 'TH') m = m.map(e => e.raw ? { el: e.el, s: h + e.s } : e)
      }
    }
    memo.set(n, m)
    return m
  }
  const val = el => el.type === 'password' ? (el.value ? '••••' : '') : clip(el.isContentEditable ? el.innerText : el.value, 90)
  const line = (e, pre) => {
    const el = e.el
    if (!e.role) return clip(e.s, 400)
    const i = idOf(el), n = e.at ? textOf(e.at) : (e.n && e.role !== 'input' ? e.n : e.n = nameOf(el))
    marks.set(i, [e.role, n])
    let s = `[${pre}${i}] ${e.role} "${n}"`
    if (e.role === 'input' || e.role === 'slider') s += (el.type && !['text', 'textarea', 'range'].includes(el.type) ? ' ' + el.type : '') + ` = "${val(el)}"`
    else if (e.role === 'select') s += ` = "${clip(el.selectedOptions[0]?.label, 60)}" {${[...el.options].slice(0, 15).map(o => clip(o.label, 40)).join('|')}${el.options.length > 15 ? '|…' : ''}}`
    else if (e.role === 'file') s += el.files.length ? ` = "${[...el.files].map(f => f.name)}"` : ''
    else if (el.checked || el.getAttribute('aria-checked') === 'true') s += ' ✓'
    if (el.getAttribute('aria-selected') === 'true') s += ' (selected)'
    if (el.getAttribute('aria-expanded')) s += el.getAttribute('aria-expanded') === 'true' ? ' (open)' : ' (closed)'
    if (el.disabled || el.getAttribute('aria-disabled') === 'true') s += ' (disabled)'
    return s
  }
  // Kept while nothing on the page changes; a style sheet can still hide things unseen, so never for long.
  const entries = () => {
    start(); eat(mo.takeRecords())
    if (!seenList || now() - seenAt > 250) { byName = null; seenList = scan(D.body || D.documentElement).filter(e => visible(e.at || e.el)); seenAt = now() }
    return seenList
  }
  // Long work lets the page draw in between, so it stays smooth at any refresh rate.
  let slice = 0
  const breathe = async () => { if (now() - slice > 4) { await turn(); slice = now() } }
  async function all(pre) {
    const out = []
    slice = now()
    for (const e of entries()) {
      await breathe()
      if (e.role !== 'frame') { out.push([e.role ? pre + idOf(e.el) : pre + 't' + idOf(e.el) + e.s.slice(0, 40), line(e, pre)]); continue }
      const b = e.el.getBoundingClientRect()
      if (b.width < 3 || b.height < 3) continue
      const p = `${pre}f${idOf(e.el)}.`
      out.push(...((await tell(e.el, { op: 'lines', pre: p }, 400).catch(() => null)) || []))
    }
    return out
  }

  // ---------- frames: agents talk to each other over private ports, whatever the origin ----------
  // A page must not learn FK: with it, it could drive another site's frame. So only the browser's own functions touch these messages, never ones the page may have changed.
  const own = (C, k) => { const f = Object.getOwnPropertyDescriptor(C.prototype, k).get; return x => apply(f, x, []) }
  // So FK itself never leaves this script. A frame takes steps only with the key of its own site: SHA-256 of FK and the site's address.
  // crypto.subtle is missing on http pages. The array makers are kept too: a changed one would be handed FK.
  const Bytes = W.Uint8Array, Words = W.Uint32Array, K = new Words(64), H = new Words(8), code = String.prototype.charCodeAt
  for (let n = 0, p = 2; n < 64; p++) {
    let prime = true
    for (let q = 2; q * q <= p; q++) if (p % q === 0) prime = false
    if (!prime) continue
    if (n < 8) H[n] = Math.sqrt(p) % 1 * 2 ** 32
    K[n++] = Math.cbrt(p) % 1 * 2 ** 32
  }
  const keyFor = site => {
    const n = FK.length + site.length, size = (n + 72) >> 6 << 6, b = new Bytes(size), h = new Words(8), w = new Words(64), r = (x, k) => x >>> k | x << 32 - k
    for (let i = 0; i < n; i++) b[i] = i < FK.length ? apply(code, FK, [i]) : apply(code, site, [i - FK.length])
    for (let i = 0; i < 8; i++) h[i] = H[i]
    b[n] = 128; b[size - 2] = n >> 5; b[size - 1] = n << 3
    for (let at = 0; at < size; at += 64) {
      for (let i = 0; i < 16; i++) w[i] = b[at + i * 4] << 24 | b[at + i * 4 + 1] << 16 | b[at + i * 4 + 2] << 8 | b[at + i * 4 + 3]
      for (let i = 16; i < 64; i++) { const x = w[i - 15], y = w[i - 2]; w[i] = w[i - 16] + (r(x, 7) ^ r(x, 18) ^ x >>> 3) + w[i - 7] + (r(y, 17) ^ r(y, 19) ^ y >>> 10) }
      let A = h[0], B = h[1], C = h[2], D = h[3], E = h[4], F = h[5], G = h[6], I = h[7]
      for (let i = 0; i < 64; i++) {
        const t = I + (r(E, 6) ^ r(E, 11) ^ r(E, 25)) + (E & F ^ ~E & G) + K[i] + w[i] | 0, u = (r(A, 2) ^ r(A, 13) ^ r(A, 22)) + (A & B ^ A & C ^ B & C) | 0
        I = G; G = F; F = E; E = D + t | 0; D = C; C = B; B = A; A = t + u | 0
      }
      h[0] += A; h[1] += B; h[2] += C; h[3] += D; h[4] += E; h[5] += F; h[6] += G; h[7] += I
    }
    let out = ''
    for (let i = 0; i < 8; i++) out += h[i] + '.'
    return out
  }
  const name = o => o[0] === 'h' ? o : 'null' // http and https; the rest have no address of their own.
  const mine = keyFor(name(W.origin)), born = new WeakMap(), getB = WeakMap.prototype.get, setB = WeakMap.prototype.set
  const send = W.postMessage, above = W.parent, Channel = W.MessageChannel, hush = Event.prototype.stopImmediatePropagation, open = MessagePort.prototype.start
  const dataOf = own(MessageEvent, 'data'), portsOf = own(MessageEvent, 'ports'), fromOf = own(MessageEvent, 'source'), siteOf = own(MessageEvent, 'origin'), innerI = own(HTMLIFrameElement, 'contentWindow'), innerF = own(HTMLFrameElement, 'contentWindow'), port1 = own(Channel, 'port1'), port2 = own(Channel, 'port2')
  // What goes up needs no secret, and must not carry one: the page above may be such an empty one.
  const up = o => apply(send, above, [{ k: NAME, ...o }, '*'])
  const told = s => { if (!top) up({ asked: s }); else if (busy && asked.length < 50) asked.push(s) }
  // A run starts or ends: dialogs in the frames are answered for as long as it lasts.
  const hold = on => { for (const f of deep('iframe,frame', D, true)) tell(f, { op: 'hold', on, say }, 500).catch(() => {}) }
  const tell = (frame, op, ms) => new Promise((ok, no) => {
    const w = frame.tagName === 'IFRAME' ? innerI(frame) : frame.tagName === 'FRAME' && innerF(frame)
    if (!w) return no(Error('that is not a frame, look again'))
    const site = apply(getB, born, [w]) // An empty frame on Android has no script of ours and never told its site.
    if (!site) return no(Error('this frame cannot be read'))
    let done = false
    // The step has begun. If it closes its own frame, no answer can come, and that is fine.
    const closed = async () => { while (!done && frame.isConnected) await sleep(50); if (!done) { clear(k); ok() } }
    const c = new Channel(), p = port1(c), k = later(() => { done = true; no(Error('the frame did not answer')) }, ms || 30000)
    apply(add, p, ['message', e => { const d = dataOf(e); if (d.on) return closed(); done = true; clear(k); d.e ? no(Error(d.e)) : ok(d.v) }])
    apply(open, p, [])
    apply(send, w, [{ k: keyFor(site), op: op.op === 'act' ? { ...op, run: held || busy > 0, say } : op }, site === 'null' ? '*' : site, [port2(c)]])
  })
  listen(W, 'message', e => {
    const d = dataOf(e)
    if (!d || d.k !== mine && d.k !== NAME) return
    apply(hush, e, [])
    if (d.k === NAME && d.born) { apply(setB, born, [fromOf(e), name(siteOf(e))]); if (busy || held) hold(true); return }
    if (d.k === NAME) return d.asked ? told(clip(d.asked, 260)) : note()
    if (top || fromOf(e) !== above) return
    const p = portsOf(e)[0], o = d.op
    if (D !== W.document) { D = W.document; live = false; seenList = byName = null }
    if (o.run) { held = true; say = o.say }
    if (o.op === 'act') o.begin = () => p.postMessage({ on: true })
    doOp(o).then(v => p.postMessage({ v }), x => p.postMessage({ e: x.message }))
  })

  if (!top) up({ born: true })

  // ---------- finding ----------
  const change = ms => new Promise(r => { const f = () => { wake.delete(f); clear(k); r() }, k = later(f, ms); wake.add(f) })
  const sleep = ms => new Promise(r => later(r, ms))
  for (const e of ['load', 'transitionend', 'animationend', 'input']) listen(W, e, ring)
  const deep = (sel, root, many) => {
    const hit = many ? [...root.querySelectorAll(sel)] : root.querySelector(sel)
    if (!many && hit) return hit
    for (const h of root.querySelectorAll('*')) { const r = roots.get(h) || h.shadowRoot; if (r) { const x = deep(sel, r, many); if (many) hit.push(...x); else if (x) return x } }
    return many ? hit : null
  }
  const pick = (role, name) => {
    const want = name.toLowerCase(), every = entries()
    // Exact names come from a table, made once per look.
    if (!byName) { byName = new Map(); for (const e of every) if (e.role && e.role !== 'frame') { const n = (e.at ? textOf(e.at) : nameOf(e.el)).toLowerCase(); byName.has(n) ? byName.get(n).push(e) : byName.set(n, [e]) } }
    // A button's value can change without the page noticing, so the name is read once more.
    const exact = byName.get(want)?.find(e => (!role || e.role === role || (role === 'click' && e.role === 'button')) && (e.at ? textOf(e.at) : nameOf(e.el)).toLowerCase() === want)
    if (exact) return exact.el
    const all = every.filter(e => e.role && e.role !== 'frame' && (!role || e.role === role || (role === 'click' && e.role === 'button')))
    const names = all.map(e => [e, (e.at ? textOf(e.at) : nameOf(e.el)).toLowerCase()])
    const hit = names.find(x => x[1] === want) || names.find(x => x[1].startsWith(want)) || names.find(x => x[1].includes(want))
      || names.find(x => [x[0].el.name, x[0].el.id, x[0].el.placeholder].some(v => typeof v === 'string' && v.toLowerCase() === want))
    return hit && hit[0].el
  }
  // A target is a ref from the snapshot (12, "f3.12"), a snapshot line (button "Save"), a visible name, or css=…
  const find = t => {
    t = String(t).trim()
    let m = /^\[?(\d+)\]?$/.exec(t)
    if (m) {
      const el = els.get(+m[1])?.deref()
      if (el && el.isConnected) return el
      const k = marks.get(+m[1]) // The page drew it again: the same role and name is the same thing.
      return k ? pick(k[0], k[1]) : null
    }
    if (t.startsWith('css=')) return deep(t.slice(4), D)
    if ((m = /^(?:\[[\w.]*\] )?(\w+) "(.*?)"/.exec(t))) return pick(m[1], m[2])
    const el = pick('', t)
    if (el) return el
    if (/[#.[>:]/.test(t)) try { return deep(t, D) } catch {}
    return null
  }
  const near = t => {
    const w = String(t).toLowerCase().replace(/[^\p{L}\p{N}]+/gu, ' ').split(' ').filter(x => x.length > 2)
    return entries().filter(e => e.role && e.role !== 'frame').map(e => [w.filter(x => nameOf(e.el).toLowerCase().includes(x.slice(0, Math.max(3, x.length - 2)))).length, e]).filter(x => x[0]).sort((a, b) => b[0] - a[0]).slice(0, 4).map(x => line(x[1], '')).join(', ')
  }
  // Is this element or text there (and visible), in this page or a frame of it?
  // A number is a ref where it was read, and a ref is looked for nowhere else.
  const digits = /^\[?(\d+)\]?$/
  async function shown(t, see, ref) {
    t = String(t)
    const m = /^\[?f(\d+)\.(.+?)\]?$/.exec(t), f = m && els.get(+m[1])?.deref()
    if (m) return !!f && f.isConnected && tell(f, { op: 'shown', t: m[2], see, ref: true }, 2000).catch(() => !!see)
    const n = digits.exec(t), el = n && !top && !ref ? null : find(t)
    if (n && (ref || top && marks.has(+n[1]))) return !!el && (!see || visible(el))
    if (el ? !see || visible(el) : !t.startsWith('css=') && (D.body?.innerText || '').toLowerCase().includes(t.toLowerCase())) return true
    for (const f of deep('iframe,frame', D, true)) if (visible(f) && await tell(f, { op: 'shown', t, see }, 500).catch(() => false)) return true
    return false
  }
  // Runs ops[name] on the target, in whichever frame holds it, as soon as it exists and is enabled.
  // The person pressed stop: what is under way ends before its next move, in the frames too.
  let halts = 0
  const going = g => { if (halts !== g) throw Error('stopped by the person') }
  async function act(t, name, arg, ms, begin) {
    start()
    const g = halts
    const m = /^\[?f(\d+)\.(.+?)\]?$/.exec(String(t))
    if (m) {
      const f = els.get(+m[1])?.deref()
      if (!f || !f.isConnected) throw Error(`frame f${m[1]} is gone, look again`)
      begin?.()
      return tell(f, { op: 'act', t: m[2], name, arg, ms }, ms + 1000)
    }
    const end = now() + ms
    for (let i = 0; ; i++) {
      going(g)
      const el = find(t)
      if (el && (name === 'read' || !el.disabled)) return begin?.(), ops[name](el, arg)
      if (!el && i % 3 === 1 && !digits.test(t)) for (const f of deep('iframe,frame', D, true)) {
        if (await tell(f, { op: 'has', t }, 200).catch(() => false)) return going(g), begin?.(), tell(f, { op: 'act', t, name, arg, ms: Math.max(200, end - now()) }, ms + 1000)
      }
      if (now() >= end) {
        if (el) throw Error(`${t} is disabled`)
        const n = near(t)
        throw Error(`cannot find ${S(t)}${n ? '. Close matches: ' + n : ''}`)
      }
      await change(Math.min(100, Math.max(1, end - now())))
    }
  }

  // ---------- acting ----------
  let leaving = false, stay = null, sent = false
  listen(W, 'beforeunload', () => { leaving = true; later(() => { leaving = false }, 3000) })
  apply(add, W, ['submit', e => { sent = !e.defaultPrevented && e.target.method !== 'dialog' && !/^_blank$/i.test(e.target.target) }])
  const flash = el => { try { el.animate([{ outline: '3px solid #f0a43a', outlineOffset: '2px' }, { outline: '3px solid transparent', outlineOffset: '6px' }], { duration: 700 }) } catch {} }
  const fire = (el, C, type, o) => el.dispatchEvent(new C(type, { bubbles: true, cancelable: true, composed: true, view: W, ...o }))
  const spot = el => {
    let b = el.getBoundingClientRect()
    if (b.bottom < 0 || b.top > innerHeight || b.right < 0 || b.left > innerWidth) { el.scrollIntoView({ block: 'center', inline: 'center', behavior: 'instant' }); b = el.getBoundingClientRect() }
    return { clientX: b.left + b.width / 2, clientY: b.top + b.height / 2, b }
  }
  const setter = (el, k) => Object.getOwnPropertyDescriptor(Object.getPrototypeOf(el), k)?.set || function (v) { this[k] = v }
  const input = (el, data) => fire(el, InputEvent, 'input', { inputType: 'insertText', data, cancelable: false })
  const done = el => fire(el, Event, 'change', { cancelable: false })
  const toggle = (el, on) => { if ((el.checked ?? el.getAttribute('aria-checked') === 'true') !== on) return ops.click(el, {}); return '' }
  const pressKey = (el, combo) => {
    const parts = combo.split('+'), key = parts.pop() || '+', mod = parts.map(x => x.toLowerCase())
    const o = { key: key === 'Space' ? ' ' : key, code: key.length === 1 ? (/[a-z]/i.test(key) ? 'Key' + key.toUpperCase() : /\d/.test(key) ? 'Digit' + key : '') : key, ctrlKey: mod.includes('ctrl'), shiftKey: mod.includes('shift'), altKey: mod.includes('alt'), metaKey: mod.includes('cmd') || mod.includes('meta') }
    o.keyCode = o.which = { Enter: 13, Tab: 9, Escape: 27, Backspace: 8, Delete: 46, Space: 32, ArrowLeft: 37, ArrowUp: 38, ArrowRight: 39, ArrowDown: 40, Home: 36, End: 35, PageUp: 33, PageDown: 34 }[key] || (key.length === 1 ? key.toUpperCase().charCodeAt(0) : 0)
    const go = fire(el, KeyboardEvent, 'keydown', o)
    if (go && !o.ctrlKey && !o.metaKey && !o.altKey) {
      const field = el.matches('input,textarea') || el.isContentEditable
      if (key === 'Enter') {
        if (fire(el, KeyboardEvent, 'keypress', o)) {
          if (el.matches('textarea') || el.isContentEditable) D.execCommand('insertText', false, '\n')
          else if (el.matches('input') && el.form) { done(el); el.form.requestSubmit(el.form.querySelector('[type=submit],button:not([type=button]):not([type=reset])') || undefined) }
          else if (el.matches('a,button,summary,[role=button]')) el.click()
        }
      } else if (key === 'Tab') {
        const f = entries().filter(e => e.role && e.role !== 'frame').map(e => e.el), i = f.indexOf(el)
        f.at((i + (o.shiftKey ? -1 : 1)) % f.length)?.focus()
      } else if (key === 'Backspace' && field) D.execCommand('delete')
      else if (key === 'Delete' && field) D.execCommand('forwardDelete')
      else if ((key === 'Space' || key.length === 1) && field) D.execCommand('insertText', false, o.key)
      else if (key === 'Space') el.click()
    } else if (go && (o.ctrlKey || o.metaKey) && key.toLowerCase() === 'a') D.execCommand('selectAll')
    fire(D.activeElement || el, KeyboardEvent, 'keyup', o)
  }
  const ops = {
    click(el, o) {
      flash(el)
      const { b, ...at } = spot(el), over = el.getRootNode().elementFromPoint?.(at.clientX, at.clientY)
      const e = { ...at, button: o.right ? 2 : 0, buttons: 1, detail: 1, pointerId: 1, pointerType: 'mouse', isPrimary: true, ...o.mod }
      const hide = over && b.width && !el.contains(over) && !over.contains(el) && !(el.labels && [...el.labels].some(l => l.contains(over)))
      fire(el, PointerEvent, 'pointerover', e); fire(el, MouseEvent, 'mouseover', e)
      fire(el, PointerEvent, 'pointerdown', e)
      if (fire(el, MouseEvent, 'mousedown', e)) (el.closest('a[href],button,input,select,textarea,[tabindex],[contenteditable]') || el).focus?.({ preventScroll: true })
      fire(el, PointerEvent, 'pointerup', { ...e, buttons: 0 }); fire(el, MouseEvent, 'mouseup', { ...e, buttons: 0 })
      sent = false
      if (o.right) { fire(el, MouseEvent, 'contextmenu', e); return '' }
      const ok = fire(el, MouseEvent, 'click', { ...e, buttons: 0 })
      if (o.twice) { fire(el, MouseEvent, 'click', { ...e, detail: 2, buttons: 0 }); fire(el, MouseEvent, 'dblclick', { ...e, detail: 2, buttons: 0 }) }
      const a = ok && el.closest('a[href]')
      if (a && /^https?:|^file:/.test(a.href) && !/^_(blank|new)$/i.test(a.target) && !a.hasAttribute('download') && !(a.href.includes('#') && a.href.split('#')[0] === location.href.split('#')[0])) sent = true
      if (sent) leaving = true
      return hide ? `covered by <${over.tagName.toLowerCase()}${over.id ? '#' + over.id : ''}>` : ''
    },
    hover(el) { const { b, ...at } = spot(el); for (const t of ['over', 'enter', 'move']) { fire(el, PointerEvent, 'pointer' + t, { ...at, bubbles: t !== 'enter' }); fire(el, MouseEvent, 'mouse' + t, { ...at, bubbles: t !== 'enter' }) } return '' },
    focus(el) { spot(el); el.focus(); return '' },
    fill(el, v) {
      flash(el); spot(el)
      if (el.type === 'checkbox' || el.type === 'radio' || el.getAttribute('role') === 'checkbox' || el.getAttribute('role') === 'switch') return toggle(el, v !== false && v !== 'false')
      if (el.tagName === 'SELECT') {
        const want = [].concat(v).map(x => String(x).toLowerCase()), o = [...el.options]
        const hit = want.map(w => o.find(x => x.value.toLowerCase() === w || x.label.trim().toLowerCase() === w) || o.find(x => x.label.toLowerCase().includes(w)))
        if (hit.some(x => !x)) throw Error(`no such option. Options: ${o.slice(0, 40).map(x => x.label.trim()).join(', ')}`)
        if (el.multiple) for (const x of o) x.selected = hit.includes(x)
        else apply(setter(el, 'value'), el, [hit[0].value]), hit[0].selected = true
        input(el, null); done(el)
        return ''
      }
      if (el.readOnly) throw Error('the field is read-only')
      el.focus({ preventScroll: true })
      if (el.isContentEditable) { const s = getSelection(); s.selectAllChildren(el); D.execCommand('insertText', false, String(v)); return '' }
      if (!('value' in el)) throw Error(`<${el.tagName.toLowerCase()}> does not take text`)
      apply(setter(el, 'value'), el, [String(v)])
      input(el, String(v)); done(el)
      return el.value === String(v) || el.type === 'password' ? '' : `the field changed it to "${clip(el.value, 60)}"`
    },
    async type(el, v) { el.focus(); for (const c of String(v)) { pressKey(D.activeElement || el, c === '\n' ? 'Enter' : c === ' ' ? 'Space' : c); await turn() } return '' },
    press(el, v) { el.focus(); sent = false; pressKey(el, v); if (sent) leaving = true; return '' },
    scroll(el) { el.scrollIntoView({ block: 'center', behavior: 'instant' }); return '' },
    upload(el, files) {
      const d = new DataTransfer()
      for (const f of files) d.items.add(new File([Uint8Array.from(atob(f.data), c => c.charCodeAt(0))], f.name, { type: f.type }))
      if (el.tagName === 'INPUT') { el.files = d.files; input(el, null); done(el) } else for (const t of ['dragenter', 'dragover', 'drop']) fire(el, DragEvent, t, { dataTransfer: d })
      return ''
    },
    async drag(el, to) {
      const z = find(to)
      if (!z) throw Error(`cannot find ${S(to)}`)
      const { b, ...a } = spot(el), d = new DataTransfer(), r = z.getBoundingClientRect(), c = { clientX: r.left + r.width / 2, clientY: r.top + r.height / 2 }, m = { pointerId: 1, isPrimary: true, buttons: 1 }
      fire(el, PointerEvent, 'pointerdown', { ...a, ...m }); fire(el, MouseEvent, 'mousedown', { ...a, ...m }); fire(el, DragEvent, 'dragstart', { ...a, dataTransfer: d })
      for (let i = 1; i <= 5; i++) { const p = { clientX: a.clientX + (c.clientX - a.clientX) * i / 5, clientY: a.clientY + (c.clientY - a.clientY) * i / 5 }, o = D.elementFromPoint(p.clientX, p.clientY) || z; fire(o, PointerEvent, 'pointermove', { ...p, ...m }); fire(o, MouseEvent, 'mousemove', { ...p, ...m }); fire(o, DragEvent, 'dragover', { ...p, dataTransfer: d }); await sleep(8) }
      fire(z, DragEvent, 'drop', { ...c, dataTransfer: d }); fire(el, DragEvent, 'dragend', { ...c, dataTransfer: d }); fire(z, PointerEvent, 'pointerup', { ...c, ...m, buttons: 0 }); fire(z, MouseEvent, 'mouseup', { ...c, ...m, buttons: 0 })
      return ''
    },
    read(el, attr) { return attr ? (attr in el && typeof el[attr] !== 'object' ? el[attr] : el.getAttribute(attr)) : 'value' in el && el.matches('input,textarea,select') ? (el.type === 'password' ? '••••' : el.value) : (el.innerText ?? el.textContent ?? '').trim() },
    inspect(el, o) {
      if (o.style) for (const k of Object.keys(o.style)) el.style.setProperty(k, o.style[k])
      if (o.attrs) for (const k of Object.keys(o.attrs)) o.attrs[k] == null ? el.removeAttribute(k) : el.setAttribute(k, o.attrs[k])
      if (o.html != null) el.innerHTML = o.html
      const c = getComputedStyle(el), b = el.getBoundingClientRect(), css = {}, rules = [], path = []
      for (const k of o.props || ['display', 'position', 'width', 'height', 'margin', 'padding', 'color', 'background-color', 'font', 'border', 'z-index', 'opacity', 'overflow', 'flex', 'grid-template-columns', 'gap']) css[k] = c.getPropertyValue(k)
      const dig = list => { for (const r of list) { if (r.selectorText) { try { if (el.matches(r.selectorText)) rules.push(clip(r.cssText, 300)) } catch {} } else if (r.cssRules && (!r.media || matchMedia(r.media.mediaText).matches)) dig(r.cssRules) } }
      for (const s of D.styleSheets) try { dig(s.cssRules) } catch { rules.push(`(rules of ${s.href} are closed: another site)`) }
      for (let e = el; e && e.nodeType === 1; e = e.parentElement) { if (e.id) { path.unshift('#' + CSS.escape(e.id)); break } path.unshift(e.tagName.toLowerCase() + (e.parentElement && e.parentElement.children.length > 1 ? `:nth-child(${[...e.parentElement.children].indexOf(e) + 1})` : '')) }
      const react = Object.keys(el).find(k => k.startsWith('__reactProps$'))
      return { css: 'css=' + path.join('>'), box: [b.x, b.y, b.width, b.height].map(Math.round), visible: visible(el), computed: css, rules: rules.slice(-25), listeners: [...(heard.get(el) || []), ...(react ? Object.keys(el[react]).filter(k => /^on[A-Z]/.test(k)) : [])], html: clip(el.outerHTML, o.max || 1500) }
    }
  }
  const settle = async () => {
    const t0 = now()
    await sleep(0)
    for (;;) {
      eat(mo.takeRecords())
      const t = now() - t0
      if (D.readyState !== 'complete' && t < 1500) { await sleep(20); continue }
      if (leaving || t > 3000 || (!flying && (now() - moved > 35 || t > 700))) return
      await sleep(12)
    }
  }
  const grab = (s, root) => { const [q, at] = s.split('@'), e = q ? root.querySelector(q) : root; return e ? ops.read(e, at) : null }
  async function step(s, ms) {
    ms = s.timeout ?? ms
    const g = halts
    if ('dialog' in s) { say = s.dialog; return hold(true) }
    if ('click' in s) return act(s.click, 'click', { mod: s.mod }, ms)
    if ('dblclick' in s) return act(s.dblclick, 'click', { twice: true }, ms)
    if ('rightclick' in s) return act(s.rightclick, 'click', { right: true }, ms)
    if ('fill' in s) { const out = []; for (const k of Object.keys(s.fill)) { await breathe(); going(g); const n = await act(k, 'fill', s.fill[k], ms); if (n) out.push(`${k}: ${n}`) } return out.join('; ') }
    if ('type' in s) return s.on == null ? ops.type(D.activeElement || D.body, s.type) : act(s.on, 'type', s.type, ms)
    if ('press' in s) return s.on == null ? ops.press(D.activeElement || D.body, s.press) : act(s.on, 'press', s.press, ms)
    if ('hover' in s) return act(s.hover, 'hover', 0, ms)
    if ('focus' in s) return act(s.focus, 'focus', 0, ms)
    if ('drag' in s) return act(s.drag, 'drag', s.to, ms)
    if ('upload' in s) return act(s.upload, 'upload', s.files, ms)
    if ('scroll' in s) {
      const h = innerHeight * 0.85, v = { down: h, up: -h, bottom: 1e9, top: -1e9 }[s.scroll]
      if (v == null) return act(s.scroll, 'scroll', 0, ms)
      const main = [D.scrollingElement, ...D.querySelectorAll('main,[role=main],div')].find(e => e && e.scrollHeight > e.clientHeight + 20 && (e === D.scrollingElement || /auto|scroll/.test(getComputedStyle(e).overflowY)))
      if (main) main.scrollBy({ top: v, behavior: 'instant' })
      return
    }
    if ('wait' in s) {
      if (typeof s.wait === 'number') return sleep(s.wait)
      const end = now() + ms
      while (!(await shown(s.wait))) { going(g); if (now() > end) throw Error(`${S(s.wait)} did not appear in ${ms} ms`); await change(100) }
      return
    }
    if ('gone' in s) {
      const end = now() + ms
      while (await shown(s.gone, true)) { going(g); if (now() > end) throw Error(`${S(s.gone)} is still there after ${ms} ms`); await change(100) }
      return
    }
    if ('read' in s) {
      if (!s.fields && !s.all) { const [t, at] = typeof s.read === 'string' && s.read.startsWith('css=') ? s.read.split('@') : [s.read]; return act(t, 'read', s.attr || at, ms) }
      const q = String(s.read).replace(/^css=/, ''), end = now() + ms
      let list
      while (!(list = deep(q, D, true)).length && now() < end) await change(100)
      return list.slice(0, s.max || 500).map(e => s.fields ? Object.fromEntries(Object.entries(s.fields).map(([k, f]) => [k, grab(f, e)])) : ops.read(e, s.attr))
    }
    if ('js' in s) return js(s.js)
    throw Error(`unknown step {${Object.keys(s)}}`)
  }
  const js = async code => {
    let f
    try { f = (0, eval)(`(async()=>(${code}\n))`) } catch (e) {
      if (!(e instanceof SyntaxError)) throw Error('this page forbids eval; use read or inspect')
      f = (0, eval)(`(async()=>{${code}\n})`)
    }
    const v = await f()
    return v instanceof Element ? line({ el: v, role: v.tagName.toLowerCase() }, '') : v === undefined ? null : v
  }
  const ready = () => D.readyState !== 'loading' ? null : new Promise(r => apply(add, D, ['DOMContentLoaded', r, { once: true }]))
  async function look(o) {
    if (o.text) { // The largest part, unless it is only a teaser next to the real text.
      const size = e => e.textContent.length, big = [...D.querySelectorAll('article,main,[role=main]')].sort((a, b) => size(b) - size(a))[0], all = D.body.innerText, part = big ? big.innerText : ''
      return { text: clip2(part.length > all.length * .3 ? part : all, o.max || 20000) }
    }
    const cur = await all('')
    const map = new Map(cur), old = last
    last = map
    let lines = cur.map(x => x[1]), gone = 0
    if (o.diff && old.size) {
      lines = cur.filter(x => old.get(x[0]) !== x[1]).map(x => (old.has(x[0]) ? '~ ' : '+ ') + x[1])
      for (const k of old.keys()) if (!map.has(k)) gone++
    }
    if (o.find) { const w = o.find.toLowerCase(); lines = lines.filter(l => l.toLowerCase().includes(w)) }
    const max = o.max || 9000, out = []
    let n = 0
    for (const l of lines) { if ((n += l.length + 1) > max) break; out.push(l) }
    return { url: location.href, title: D.title, lines: out, more: lines.length - out.length, gone, diff: !!(o.diff && old.size) }
  }
  const clip2 = (s, n) => (s = String(s || '').replace(/\n{3,}/g, '\n\n')).length > n ? s.slice(0, n) + `\n… ${s.length - n} more characters` : s
  async function doOp(o, id) {
    // Before anything waits: a page may still be loading with steps in the queue.
    if (o.op === 'halt') { halts++; ring(); for (const f of deep('iframe,frame', D, true)) tell(f, { op: 'halt' }, 500).catch(() => {}); return }
    if (o.op === 'hold') { held = o.on; say = o.say; return hold(o.on) }
    const g = halts
    await ready()
    going(g)
    start()
    switch (o.op) {
      case 'lines': return all(o.pre)
      case 'has': return !!find(o.t)
      case 'shown': return shown(o.t, o.see, o.ref)
      case 'act': return act(o.t, o.name, o.arg, o.ms, o.begin)
      case 'see': if (!o.now) await settle(); return look(o)
      case 'inspect': return act(o.target, 'inspect', o, o.ms || 3000)
      case 'logs': {
        if (o.body != null) { const r = net.find(x => x.url.includes(o.body) && x.body); return r ? clip2(await r.body(), o.max || 20000) : 'no stored response matches' }
        const w = (o.find || '').toLowerCase(), f = l => l.filter(x => x.toLowerCase().includes(w)).slice(-(o.max || 40))
        return { console: f(logs), network: f(net.map(r => `${r.method} ${r.status || '…'} ${r.ms}ms ${clip(r.url, 200)}`)), files: performance.getEntriesByType('resource').length }
      }
      case 'run': {
        busy++; say = null; asked = []; hold(true)
        try {
          for (let i = o.from; i < o.steps.length; i++) {
            post({ t: 's', id, k: i })
            let v
            try { going(g); v = await step(o.steps[i], o.ms); going(g) } catch (e) { return { failed: i, why: e.message, asked, see: await look({ diff: true, max: 3000 }) } }
            if (v !== undefined && v !== '') post({ t: 'p', id, k: i, v })
            await null
            if (!leaving) await ('fill' in o.steps[i] ? turn() : sleep(0)) // Lets a script's own redirect show itself.
            // The page is on its way out: the next document takes the rest of the steps.
            if (leaving) { await Promise.race([sleep(15000), new Promise(r => { stay = r })]); leaving = false }
            post({ t: 'd', id, k: i })
          }
          if (o.quiet) return { asked }
          await settle()
          return { asked, see: await look({ diff: true, max: o.max || 4000 }) }
        } finally { busy--; say = null; hold(busy > 0) }
      }
    }
    throw Error('unknown op')
  }
  Object.defineProperty(W, NAME, {
    value(n, id, o) {
      if (n !== N) return
      if (o.op === 'stay') { if (stay) stay(); return }
      if (o.op === 'rec') { rec = o.on; return }
      if (o.op === 'idle') { post({ t: 'idle', ok: !typed && !flying && ![...D.querySelectorAll('video,audio')].some(m => !m.paused) && !D.pictureInPictureElement }); return }
      doOp(o, id).then(v => post({ t: 'r', id, v }), e => post({ t: 'r', id, e: e.message || String(e) }))
    }
  })

  // ---------- the person: shortcuts, unsaved typing, recorder, address and icon ----------
  let rec = false, typed = false
  const tag = el => { const e = el.closest('a[href],button,input,select,textarea,summary,[role],[contenteditable]') || el, r = roleOf(e) || 'click'; return `${r} "${nameOf(e)}"` }
  listen(W, 'click', e => { if (rec && e.isTrusted && !e.target.closest('input:not([type=submit]):not([type=button]),select,textarea,label')) post({ t: 'rec', s: { click: tag(e.composedPath()[0]) } }) })
  // Typing in a frame counts for the whole page.
  const note = () => { typed = true; if (!top) up({ typed: true }) }
  listen(W, 'input', e => { if (e.isTrusted) note() })
  listen(W, 'change', e => {
    if (!e.isTrusted) return
    note()
    const el = e.target
    if (rec) post({ t: 'rec', s: { fill: { [tag(el)]: el.type === 'password' ? '{{password}}' : el.type === 'checkbox' || el.type === 'radio' ? el.checked : el.tagName === 'SELECT' ? el.selectedOptions[0]?.label : el.value } } })
  })
  listen(W, 'submit', () => { typed = false })
  listen(W, 'keydown', e => {
    if (rec && e.isTrusted && e.key === 'Enter' && e.target.matches?.('input')) { const el = e.target; if (el.value && el.type !== 'password') post({ t: 'rec', s: { fill: { [tag(el)]: el.value } } }); post({ t: 'rec', s: { press: 'Enter', on: tag(el) } }) }
    const k = (e.ctrlKey ? 'ctrl+' : '') + (e.altKey ? 'alt+' : '') + (e.shiftKey ? 'shift+' : '') + (/^(Key|Digit)/.test(e.code) ? e.code.replace(/Key|Digit/, '') : e.key).toLowerCase()
    if (e.isTrusted && Object.hasOwn(KEYS, k)) { e.preventDefault(); e.stopImmediatePropagation(); post({ t: 'key', k: KEYS[k] }) }
  })
  if (!top) return
  apply(add, W, ['focus', e => { if (e.target === W) post({ t: 'touch' }) }])
  // The reader button shows on pages with enough running text.
  const wordy = () => { let n = 0; for (const p of D.querySelectorAll('p')) if ((n += (p.textContent || '').length) > 1500) return post({ t: 'text' }) }
  let at = location.href
  const tick = () => { if (location.href !== at) { at = location.href; post({ t: 'url' }); later(() => post({ t: 'url' }), 120) } } // Again a little later: WebView2 learns the new address after us.
  for (const k of ['pushState', 'replaceState']) { const f = history[k]; history[k] = function () { const r = apply(f, this, arguments); tick(); return r } }
  for (const e of ['popstate', 'hashchange']) listen(W, e, tick)
  const icon = () => { const l = D.querySelector('link[rel~=icon]'); post({ t: 'icon', u: l ? l.href : /^http/.test(location.protocol) ? location.origin + '/favicon.ico' : '' }) }
  post({ t: 'hello', u: location.href })
  Promise.resolve(ready()).then(() => { icon(); later(wordy, 400) })
})(/*ARGS*/)
