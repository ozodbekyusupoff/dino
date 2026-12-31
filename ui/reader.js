// Shows only the text and pictures of the page, over the page itself. Runs again to go back.
(function (theme, close, none) {
  const old = document.getElementById('dino-reader')
  if (old) { old.remove(); return }
  const score = e => { let n = 0; for (const p of e.querySelectorAll('p')) n += p.textContent.length; return n / (1 + e.querySelectorAll('a').length * .02) }
  // The smallest element that still holds most of the page's running text.
  const top = [...document.querySelectorAll('article')].sort((a, b) => score(b) - score(a))[0]
  let best = top && score(top) > score(document.body) * .4 ? top : document.querySelector('main,[role=main]') || document.body, full = score(best)
  for (;;) { const k = [...best.children].find(c => score(c) > full * .85); if (!k) break; best = k }
  const KEEP = new Set(['P', 'H1', 'H2', 'H3', 'H4', 'UL', 'OL', 'LI', 'BLOCKQUOTE', 'PRE', 'CODE', 'EM', 'STRONG', 'B', 'I', 'A', 'IMG', 'FIGURE', 'FIGCAPTION', 'BR', 'TABLE', 'TBODY', 'THEAD', 'TR', 'TD', 'TH', 'SUP', 'SUB', 'HR'])
  const DROP = new Set(['SCRIPT', 'STYLE', 'NOSCRIPT', 'TEMPLATE', 'NAV', 'ASIDE', 'FOOTER', 'FORM', 'BUTTON', 'IFRAME', 'INPUT', 'SELECT', 'TEXTAREA', 'svg', 'VIDEO', 'AUDIO'])
  // Built from scratch with a few safe tags, so nothing of the page's own code comes along.
  const copy = (from, to) => {
    for (const n of from.childNodes) {
      if (n.nodeType === 3) { to.append(n.data); continue }
      if (n.nodeType !== 1 || DROP.has(n.tagName) || !n.checkVisibility?.()) continue
      if (!KEEP.has(n.tagName)) { copy(n, to); continue }
      const e = document.createElement(n.tagName)
      if (n.tagName === 'A' && /^https?:/.test(n.href)) e.href = n.href
      if (n.tagName === 'IMG') { const s = n.currentSrc || n.src; if (!/^(https?:|data:image)/.test(s) || n.clientWidth < 80) continue; e.src = s; e.alt = n.alt }
      copy(n, e)
      if (e.tagName === 'IMG' || e.tagName === 'BR' || e.tagName === 'HR' || e.textContent.trim() || e.querySelector('img')) to.append(e)
    }
  }
  const host = document.createElement('div'); host.id = 'dino-reader'
  host.style.cssText = 'all:initial;position:fixed;inset:0;z-index:2147483647'
  const root = host.attachShadow({ mode: 'open' }), dark = theme === 'dark' || (theme !== 'light' && matchMedia('(prefers-color-scheme:dark)').matches)
  const css = new CSSStyleSheet()
  css.replaceSync(`:host{color-scheme:${dark ? 'dark' : 'light'}}div{height:100%;overflow:auto;overscroll-behavior:contain;background:${dark ? '#141a16' : '#fbfaf5'};color:${dark ? '#dfe7e1' : '#1d241f'};font:19px/1.65 ui-serif,Charter,Georgia,serif}main{max-width:38em;margin:0 auto;padding:64px 24px 120px;overflow-wrap:break-word}h1{font-size:1.9em;line-height:1.2;text-wrap:balance;margin:0 0 .3em}h2,h3,h4{line-height:1.3;margin:1.6em 0 .4em}small{font:14px system-ui;opacity:.7}img{max-width:100%;height:auto;border-radius:8px}a{color:${dark ? '#7ddba9' : '#17734a'}}pre{overflow:auto;font-size:.8em;padding:1em;background:#8882;border-radius:8px}blockquote{margin:1em 0;padding-left:1em;border-left:3px solid #8886}table{border-collapse:collapse;font-size:.85em}td,th{border:1px solid #8885;padding:.4em .6em}button{position:fixed;top:16px;right:22px;width:40px;height:40px;border:0;border-radius:50%;background:#8883;color:inherit;font:20px system-ui;cursor:pointer}button:focus-visible{outline:2px solid currentColor}`)
  root.adoptedStyleSheets = [css]
  const box = document.createElement('div'), m = document.createElement('main'), h = document.createElement('h1'), s = document.createElement('small'), x = document.createElement('button')
  box.tabIndex = -1; h.textContent = (document.querySelector('h1')?.innerText || document.title).trim(); s.textContent = location.hostname.replace(/^www\./, ''); x.textContent = '×'; x.setAttribute('aria-label', close); x.onclick = () => host.remove()
  const body = document.createElement('section'); copy(best, body)
  const twin = [...body.querySelectorAll('h1')].find(e => e.textContent.trim() === h.textContent); twin?.remove()
  if (body.textContent.trim().length < 200) body.textContent = none
  m.append(h, s, body); box.append(m, x); root.append(box)
  box.addEventListener('keydown', e => { if (e.key === 'Escape') host.remove() })
  document.documentElement.append(host); box.focus()
})(.../*ARGS*/)
