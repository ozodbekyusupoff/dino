// Shared by the bar and the side panels: talking to the browser, icons, colours and the list of tabs.
'use strict'
const $ = id => document.getElementById(id), send = o => window.ipc.postMessage(JSON.stringify(typeof o === 'string' ? { cmd: o } : o))
const KEYS = window.KEYS || {}
let T = TEXT.en
const NS = 'http://www.w3.org/2000/svg'
const icon = d => { const s = document.createElementNS(NS, 'svg'), p = document.createElementNS(NS, 'path'); s.setAttribute('class', 'i'); s.setAttribute('viewBox', '0 0 18 18'); s.setAttribute('aria-hidden', 'true'); p.setAttribute('d', d); s.append(p); return s }
const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; return e }
const I = {
  x: 'M5 5l8 8M13 5l-8 8', lens: 'M8 13.500a5.500 5.500 0 1 0 0-11 5.500 5.500 0 0 0 0 11zM12 12l4 4', clock: 'M9 16A7 7 0 1 0 9 2a7 7 0 0 0 0 14zM9 5v4l2.500 2', lock: 'M4.500 8h9v7h-9zM6 8V5.500a3 3 0 0 1 6 0V8',
  star: 'M9 2l2.200 4.500 4.900.7-3.500 3.500.8 4.900L9 13.200l-4.400 2.400.8-4.900L1.900 7.200l4.900-.7z', plus: 'M9 3.500v11M3.500 9h11', tab: 'M2.500 4.500h13v9.500h-13zM2.500 7.500h13', eye: 'M1.500 9S4 4 9 4s7.500 5 7.500 5S14 14 9 14 1.500 9 1.500 9zM9 11a2 2 0 1 0 0-4 2 2 0 0 0 0 4z',
  go: 'M9 16A7 7 0 1 0 9 2a7 7 0 0 0 0 14zM2 9h14M9 2c2.500 2 2.500 12 0 14M9 2C6.500 4 6.500 14 9 16', do: 'M4 2.500l10 5.500-4.500 1.300L7.500 14z', flows: 'M4 5.500h7a3 3 0 0 1 0 6H5M7 9l-2.500 2.500L7 14', tabs: 'M2.500 4.500h13v9.500h-13zM2.500 7.500h13', inspect: 'M6 5L2 9l4 4M12 5l4 4-4 4', logs: 'M3 4.500h12M3 9h12M3 13.500h7', shot: 'M2.500 5.500h3L7 3.500h4l1.500 2h3v8.500h-13zM9 12a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5z',
  down: 'M9 3v8M5.500 8L9 11.500 12.500 8M3.500 14.500h11', gear: 'M9 11.500a2.500 2.500 0 1 0 0-5 2.500 2.500 0 0 0 0 5zM9 1.800v2.200M9 14v2.200M1.800 9H4M14 9h2.200M3.900 3.900l1.600 1.600M12.500 12.500l1.600 1.600M3.900 14.100l1.600-1.600M12.500 5.500l1.600-1.600',
  book: 'M3 3.500h4.500L9 5l1.500-1.500H15V14h-4.500L9 15.500 7.500 14H3zM9 5v10', split: 'M2.500 3.500h13v11h-13zM9 3.500v11', side: 'M2.500 3.500h13v11h-13zM7 3.500v11', mask: 'M2 6c3-1.500 11-1.500 14 0 0 4-1.500 6-4 6-1.500 0-2-1.500-3-1.500S7.500 12 6 12c-2.500 0-4-2-4-6z', robot: 'M4 6.500h10v8H4zM9 6.500v-3M7 10v.6M11 10v.6M1.800 9.500v2M16.200 9.500v2', shield: 'M9 2l5.500 2v4.500c0 3.500-2.500 6-5.500 7.500-3-1.500-5.500-4-5.500-7.500V4z', print: 'M5 7V2.500h8V7M5 12.500H2.500V7h13v5.500H13M5 10.500h8v5H5z', undo: 'M6 4L3 7l3 3M3 7h7.500a4 4 0 0 1 0 8H7', dot: 'M9 5.500a3.500 3.500 0 1 0 0 7 3.500 3.500 0 0 0 0-7z', pause: 'M6.500 4v10M11.500 4v10', play: 'M5.500 3.500L14 9l-8.500 5.500z', home: 'M3 8.500L9 3l6 5.500V15h-4v-4H7v4H3z'
}
const paint = (theme, color) => { const dark = theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme:dark)').matches); const r = document.documentElement; r.classList.toggle('dark', dark); r.dataset.color = color || ''; try { localStorage.paint = JSON.stringify([theme, color]) } catch {} }
// The last look is put on before the browser answers, so a page never flashes.
try { paint(...JSON.parse(localStorage.paint)) } catch { paint('', '') }
let look = ['', '']
matchMedia('(prefers-color-scheme:dark)').addEventListener('change', () => paint(...look))
const short = u => (u || '').replace(/^https?:\/\/(www\.)?/, '').replace(/\/$/, '')
const letter = t => el('span', 'pic', (short(t.url || t.title || '?')[0] || '?').toUpperCase())
const picture = (src, t) => { const p = el('img', 'pic'); p.alt = ''; p.referrerPolicy = 'no-referrer'; p.onerror = () => p.replaceWith(letter(t)); p.src = src; return p }

let shownTabs = null, drag = null, naming = 0
function tabItem(t, s) {
  const e = el('div', 'tab'); e.dataset.id = t.id; e.setAttribute('role', 'tab')
  const x = el('button', 'x'); x.append(icon(I.x)); x.tabIndex = -1
  x.onclick = ev => { ev.stopPropagation(); send({ cmd: 'close', tab: t.id }) }
  x.onmousedown = ev => ev.stopPropagation()
  e.append(el('span'), el('span', 'name'), x)
  e.onkeydown = ev => { if (ev.target === e && (ev.key === 'Enter' || ev.key === ' ')) { ev.preventDefault(); send({ cmd: 'show', tab: t.id }) } }
  return e
}
function drawTabs(box, s) {
  shownTabs = box
  const side = box.classList.contains('list'), old = new Map([...box.querySelectorAll('.tab')].map(e => [+e.dataset.id, e])), want = []
  let pins = box.querySelector('.pins'), group = 0
  for (const t of s.tabs) {
    const g = t.group && s.groups.find(g => g.id === t.group)
    if (g && g.id !== group) want.push(groupItem(box, g))
    group = g ? g.id : 0
    const e = old.get(t.id) || tabItem(t, s)
    old.delete(t.id)
    const half = s.pair && s.pair.includes(t.id) && s.pair.includes(s.front) && t.id !== s.front
    e.className = 'tab' + (t.id === s.front ? ' on' : half ? ' half' : '') + (t.private ? ' private' : '') + (t.asleep ? ' asleep' : '') + (t.robot ? ' robot' : '') + (t.pin ? ' pin' : '')
    if (g) e.dataset.c = g.color; else delete e.dataset.c
    e.hidden = !!(g && g.shut && t.id !== s.front)
    e.setAttribute('aria-selected', t.id === s.front); e.tabIndex = t.id === s.front ? 0 : -1
    const name = t.title || t.url || (t.private ? T.private_tab : T.new)
    e.children[1].textContent = name; e.title = name; e.children[2].setAttribute('aria-label', T.close)
    const pic = t.loading ? 'spin' : t.icon || (t.url ? 'none' : 'dino.svg')
    if (e.dataset.pic !== pic) { e.dataset.pic = pic; e.children[0].replaceWith(pic === 'spin' ? el('span', 'spin') : pic === 'none' ? letter(t) : picture(pic, t)) }
    if (t.pin && side) { if (!pins) { pins = el('div', 'pins'); box.prepend(pins) } if (!want.includes(pins)) want.push(pins); pins.append(e) } else want.push(e)
  }
  for (const e of old.values()) e.remove()
  want.forEach((e, i) => { if (box.children[i] !== e) box.insertBefore(e, box.children[i] || null) })
  while (box.children.length > want.length) box.lastChild.remove()
}
function groupItem(box, g) {
  let e = box.querySelector(`.group[data-g="${g.id}"]`)
  if (!e) {
    e = el('button', 'group'); e.dataset.g = g.id; e.append(el('span'))
    e.onclick = () => { if (naming !== g.id) send({ cmd: `@${g.id}:g_shut` }) }
    e.oncontextmenu = ev => { ev.preventDefault(); send({ cmd: 'groupmenu', group: g.id }) }
  }
  e.dataset.c = g.color; e.dataset.name = g.name; e.classList.toggle('shut', g.shut); e.setAttribute('aria-expanded', !g.shut)
  if (naming !== g.id) e.firstChild.textContent = g.name || `${T.group} ${g.id}`
  return e
}
function nameGroup(id) {
  const e = shownTabs?.querySelector(`.group[data-g="${id}"]`)
  if (!e || !e.offsetParent) return // The other list of tabs is hidden.
  naming = id
  const i = el('input'), end = ok => { if (naming !== id) return; naming = 0; if (ok) send({ cmd: 'named', group: id, name: i.value }); i.replaceWith(el('span', '', (ok ? i.value : e.dataset.name) || `${T.group} ${id}`)) }
  i.value = e.dataset.name; i.placeholder = T.group; i.setAttribute('aria-label', T.g_name); i.maxLength = 40
  i.onkeydown = ev => { ev.stopPropagation(); if (ev.key === 'Enter') end(true); if (ev.key === 'Escape') end(false) }
  i.onblur = () => end(true)
  e.firstChild.replaceWith(i); i.focus(); i.select()
}
function handleTabs(box, phone) {
  const side = box.classList.contains('list')
  box.addEventListener('mousedown', e => {
    const t = e.target.closest('.tab')
    if (!t) return
    const id = +t.dataset.id
    if (e.button === 1) { e.preventDefault(); return send({ cmd: 'close', tab: id }) }
    if (e.button || phone()) return
    send({ cmd: 'show', tab: id }); drag = { id, t }
  })
  box.addEventListener('contextmenu', e => { const t = e.target.closest('.tab'); if (t) { e.preventDefault(); send({ cmd: 'tabmenu', tab: +t.dataset.id }) } })
  addEventListener('mousemove', e => {
    if (!drag) return
    if (!e.buttons) return void (drag = null)
    const r0 = drag.t.getBoundingClientRect(), over = document.elementFromPoint(side ? r0.left + 20 : e.clientX, side ? e.clientY : r0.top + 10)?.closest('.tab')
    if (!over || over === drag.t) return
    const r = over.getBoundingClientRect(), all = [...box.querySelectorAll('.tab')], i = all.indexOf(over), mine = all.indexOf(drag.t), p = side ? e.clientY - r.top - r.height / 2 : e.clientX - r.left - r.width / 2
    if (i > mine ? p > 0 : p < 0) send({ cmd: 'move', tab: drag.id, to: i })
  })
  addEventListener('mouseup', () => { drag = null })
}
const keys = () => addEventListener('keydown', e => {
  const k = (e.ctrlKey ? 'ctrl+' : '') + (e.altKey ? 'alt+' : '') + (e.shiftKey ? 'shift+' : '') + (/^(Key|Digit)/.test(e.code) ? e.code.replace(/Key|Digit/, '') : e.key).toLowerCase()
  if (Object.hasOwn(KEYS, k)) { e.preventDefault(); send(KEYS[k]) }
})
const DINO = '<svg class="dino" viewBox="20 60 480 396" role="img" aria-label="Dino"><g fill="var(--spike,#8fd6ae)"><path d="M96 236l-44-26 48-22zM104 316l-52-6 38-38zM136 388l-50 18 18-50zM112 160l-28-42 52 6z"/></g><path fill="var(--dino,#1c8a59)" d="M100 256c0-92 66-158 158-158h70c70 0 124 46 124 104v26c0 20-14 34-34 34H300c-10 0-16 6-16 15v137H132c-22-44-32-98-32-158z"/><g class="jaw"><path fill="var(--dino,#1c8a59)" d="M270 292h122c12 0 20 9 18 20-6 34-36 56-76 56h-22c-14 0-22 8-22 22v24h-60z"/></g><circle cx="300" cy="180" r="33" fill="#fff"/><g class="look"><circle cx="304" cy="180" r="21" fill="#10231a"/><circle cx="311" cy="172" r="7" fill="#fff"/></g><rect class="lid" x="264" y="146" width="72" height="70" rx="30"/><circle cx="412" cy="188" r="9" fill="#10231a"/></svg>'
// Its eye follows the pointer.
const alive = box => { box.innerHTML = DINO; const s = box.firstChild, l = s.querySelector('.look'); addEventListener('pointermove', e => { const r = s.getBoundingClientRect(), x = e.clientX - r.left - r.width * .58, y = e.clientY - r.top - r.height * .3, d = Math.hypot(x, y) || 1, k = Math.min(9, d / 12); l.setAttribute('transform', `translate(${(x / d * k).toFixed(1)} ${(y / d * k).toFixed(1)})`) }); return s }
