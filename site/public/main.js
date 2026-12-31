const $ = (id) => document.getElementById(id)
// ---------- the right download ----------
const ua = navigator.userAgent, get = $('get')
const os = /Android/.test(ua) ? ['Android', 'Dino.apk'] : /iPhone|iPad/.test(ua) ? null : /Windows/.test(ua) ? ['Windows', 'Dino-Setup.exe'] : /Mac/.test(ua) ? ['macOS', 'Dino.dmg'] : /Linux|X11/.test(ua) ? ['Linux', ''] : null
if (os) { get.textContent = get.dataset.get + os[0]; if (os[1]) get.href = get.dataset.base + os[1] }

// ---------- the demo: Dino's own page script, answering here instead of to a browser ----------
const waits = new Map()
let calls = 0
window.dinoDemo = { postMessage(s) { const m = JSON.parse(s); if (m.t === 'r') { waits.get(m.id)?.(m); waits.delete(m.id) } } }
const loaded = new Promise((yes, no) => { const s = document.createElement('script'); s.src = '/agent.js'; s.onload = yes; s.onerror = no; document.head.append(s) })
const ask = async (op) => {
  await loaded
  const id = ++calls
  return new Promise((yes, no) => {
    waits.set(id, (m) => m.e ? no(Error(m.e)) : yes(m.v))
    setTimeout(() => no(Error('no answer')), 8000)
    window._dino('demo', id, op)
  })
}
const sheet = $('sheet'), sent = $('sent'), got = $('got'), names = [...sheet.querySelectorAll('label')].map((l) => l.firstChild.data), values = JSON.parse(sheet.dataset.values)
const lang = document.documentElement.lang
const show = (v, t) => {
  got.textContent = v.lines.join('\n') + (v.more ? `\n… +${v.more}` : '')
  $('ms').textContent = (Math.round(t * 10) / 10).toLocaleString(lang === 'en' ? 'en' : 'ru') + ' ms'
  $('on').hidden = false
}
const run = async (op, text, pick) => {
  sent.textContent = text
  for (const b of [$('fill'), $('see')]) b.disabled = true
  try { const t = performance.now(), v = await ask(op); const ms = performance.now() - t; show(pick(v), ms) } catch { got.textContent = document.querySelector('.wire').dataset.slow }
  for (const b of [$('fill'), $('see')]) b.disabled = false
}
const clear = () => { sheet.reset(); sent.textContent = got.textContent = $('ms').textContent = ''; $('on').hidden = true }
sheet.addEventListener('submit', (e) => e.preventDefault())
$('empty').addEventListener('click', clear)
$('fill').addEventListener('click', async () => {
  clear()
  await ask({ op: 'see', max: 100 }).catch(() => {}) // What the AI has seen before, so the answer holds only the changes.
  const steps = names.map((n, i) => ({ fill: { [n]: values[i] } }))
  run({ op: 'run', from: 0, steps, ms: 3000, max: 4000 }, 'do [\n' + steps.map((s) => '  ' + JSON.stringify(s)).join(',\n') + '\n]', (v) => v.see)
})
$('see').addEventListener('click', () => run({ op: 'see', max: 9000 }, 'see {}', (v) => v))
for (const b of document.querySelectorAll('.cmd button')) b.addEventListener('click', async () => { const was = b.textContent; await navigator.clipboard.writeText(b.previousElementSibling.textContent); b.textContent = b.dataset.ok; setTimeout(() => { b.textContent = was }, 1500) })
