const $ = (id) => document.getElementById(id), all = (s) => document.querySelectorAll(s), still = matchMedia('(prefers-reduced-motion: reduce)').matches
// ---------- the right download ----------
const ua = navigator.userAgent, get = $('get')
const os = /Android/.test(ua) ? ['Android', 'Dino.apk'] : /iPhone|iPad/.test(ua) ? null : /Windows/.test(ua) ? ['Windows', 'Dino-Setup.exe'] : /Mac/.test(ua) ? ['macOS', 'Dino.dmg'] : /Linux|X11/.test(ua) ? ['Linux', ''] : null
if (get && os) { get.textContent = get.dataset.get + os[0]; if (os[1]) get.href = get.dataset.base + os[1] }
else if (get) get.nextElementSibling.hidden = true // Both would say the same.

for (const b of all('.cmd button')) b.addEventListener('click', async () => { const was = b.textContent; await navigator.clipboard.writeText(b.previousElementSibling.textContent); b.textContent = b.dataset.ok; setTimeout(() => { b.textContent = was }, 1500) })

// ---------- colours ----------
const root = document.documentElement, pick = (c) => { if (c) root.dataset.color = c; else delete root.dataset.color; try { localStorage.color = c } catch {} for (const b of all('.colors button')) b.setAttribute('aria-pressed', b.dataset.c === c) }
for (const b of all('.colors button')) b.addEventListener('click', () => pick(b.dataset.c))
if ($('dino')) { pick(root.dataset.color || ''); start() }

function start() {
  // ---------- the dino looks at the pointer ----------
  const dino = $('dino').firstElementChild, look = dino.querySelector('.look')
  addEventListener('pointermove', (e) => { const r = dino.getBoundingClientRect(), x = e.clientX - r.left - r.width * .58, y = e.clientY - r.top - r.height * .3, d = Math.hypot(x, y) || 1, k = Math.min(9, d / 12); look.setAttribute('transform', `translate(${(x / d * k).toFixed(1)} ${(y / d * k).toFixed(1)})`) }, { passive: true })
  const bite = () => { dino.classList.remove('eat'); void dino.getBoundingClientRect(); dino.classList.add('eat') }

  // ---------- the demo: Dino's own page script, answering here instead of to a browser ----------
  const waits = new Map()
  let calls = 0
  window.dinoDemo = { postMessage(s) { const m = JSON.parse(s); if (m.t === 'r') { waits.get(m.id)?.(m); waits.delete(m.id) } } }
  let agent
  const ask = async (op) => {
    await (agent ??= new Promise((yes, no) => { const s = document.createElement('script'); s.src = '/agent.js'; s.onload = yes; s.onerror = no; document.head.append(s) }))
    const id = ++calls
    return new Promise((yes, no) => {
      waits.set(id, (m) => m.e ? no(Error(m.e)) : yes(m.v))
      setTimeout(() => no(Error('no answer')), 8000)
      window._dino('demo', id, op)
    })
  }
  const demo = $('demo'), sheet = $('sheet'), log = $('log'), sees = $('sees'), names = [...sheet.querySelectorAll('label')].filter((l) => l.offsetParent).map((l) => l.firstChild.data), values = JSON.parse(sheet.dataset.values)
  const line = (kind, text, ms) => { const l = document.createElement('li'), b = document.createElement('b'); b.textContent = kind; l.append(b, text); if (ms != null) { const s = document.createElement('span'); s.textContent = (Math.round(ms * 10) / 10).toLocaleString(root.lang === 'en' ? 'en' : 'ru') + ' ms'; l.append(s) } log.append(l) }
  const timed = async (op) => { const t = performance.now(), v = await ask(op); return [v, performance.now() - t] }
  const busy = async (f) => { for (const b of [$('again'), $('see')]) b.disabled = true; try { await f() } catch { log.replaceChildren(); line('', demo.dataset.slow) } for (const b of [$('again'), $('see')]) b.disabled = false }
  const fill = () => busy(async () => {
    sees.hidden = true; log.hidden = false; log.replaceChildren(); sheet.reset(); sheet.classList.remove('done')
    const [, a] = await timed({ op: 'see', max: 100 })
    line(demo.dataset.look, demo.dataset.start, a)
    if (!still) await new Promise((r) => setTimeout(r, 500))
    const [, b] = await timed({ op: 'run', from: 0, steps: names.map((n, i) => ({ fill: { [n]: values[i] } })), ms: 3000, max: 4000 })
    // The fields are already full here. Only their showing is spread out, so that an eye can follow.
    sheet.classList.add('done'); bite()
    line(demo.dataset.act, demo.dataset.done.replace('20', names.length), b) // A phone shows fewer fields.
  })
  // It starts by itself, so it must not pull the reader's screen or keyboard to the form.
  for (const i of sheet.elements) i.focus = i.scrollIntoView = () => {}
  sheet.addEventListener('submit', (e) => e.preventDefault())
  $('again').addEventListener('click', fill)
  $('see').addEventListener('click', () => busy(async () => { const v = await ask({ op: 'see', max: 9000 }); sees.textContent = v.lines.join('\n'); sees.hidden = false; log.hidden = true }))
  dino.addEventListener('click', fill)
  setTimeout(fill, 600)

  // ---------- the race ----------
  const race = () => { for (const r of all('.race')) { r.classList.remove('run'); void r.offsetWidth; r.classList.add('run') } }
  $('play').addEventListener('click', race)
  if (!still) new IntersectionObserver((e, o) => { if (e[0].isIntersecting) { o.disconnect(); race() } }, { threshold: .4 }).observe(document.querySelector('.race'))
}
