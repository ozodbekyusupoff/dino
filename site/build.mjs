// Builds the three language versions, the live demo and the sitemap into public/.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import langs from './text.mjs'
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8')
const n = JSON.parse(read('numbers.json'))
const site = 'https://dino-browser.web.app', repo = 'https://github.com/ozodbekyusupoff/dino', file = (f) => `${repo}/releases/latest/download/${f}`
const me = 'https://ozodbeksobirjonovich.uz', by = { '@id': `${me}/#person` }
const out = (p, s) => { const f = new URL('public/' + p, import.meta.url); mkdirSync(new URL('.', f), { recursive: true }); writeFileSync(f, s) }
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;')
const logo = read('../ui/dino.svg').trim()
// The head alone, without the green tile: it stands in the hero.
const head = logo.replace('<svg ', '<svg class="dino" aria-hidden="true" ').replace(/viewBox="[^"]*"/, 'viewBox="44 84 420 330"').replace(/<rect[^>]*\/>/, '')
const values = ['Ada', 'Lovelace', 'Analytical Engines', 'ada@example.com', '+44 20 7946 0000', 'St James’s Square', '12', 'London', 'Westminster', 'United Kingdom', 'SW1Y 4JH', 'Brass gears', '40 mm', 'Bronze', '250', 'Tuesday', 'By hand', 'For the engine', 'NOTE-G', 'Ring twice']
const ld = (t, f) => JSON.stringify({ '@context': 'https://schema.org', '@graph': [
  { '@type': 'WebSite', '@id': `${site}/#website`, url: `${site}/`, name: 'Dino', inLanguage: ['en', 'ru', 'uz'], creator: by },
  { '@type': 'SoftwareApplication', '@id': `${site}/#app`, name: 'Dino', url: `${site}/`, description: f(t.desc), applicationCategory: 'BrowserApplication', operatingSystem: 'Windows, macOS, Linux, Android', softwareVersion: n.ver, downloadUrl: `${repo}/releases/latest`, license: 'https://opensource.org/license/mit', offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, creator: by },
  { '@type': 'Person', ...by, name: 'Ozodbek Yusupov', alternateName: ['Ozodbek Sobirjonovich', 'Ozodbek Yusupoff'], url: me }] }).replace(/</g, '\\u003c')
const page = (t) => {
  const num = (x) => t.lang === 'en' ? String(x) : String(x).replace('.', ',')
  const big = (x) => x > 9999 ? String(x).replace(/\B(?=(\d{3})+$)/g, t.lang === 'en' ? ',' : ' ') : String(x)
  const f = (s) => s.replace(/\{(ver|exe|mac|pw|date)\}/g, (_, k) => k === 'exe' ? num(n.exe) : n[k])
  const mb = (k) => `${num(n.files[k])} ${t.size}`
  const get = (k, name) => `<a class="get" href="${file(k)}"><b>${name}</b><span>${mb(k)}</span></a>`
  const most = Math.max(...n.speed.map((r) => r[1]))
  const bar = (who, v, c) => `<div class="bar ${c}"><span>${who}</span><i style="--v:${(v / most).toFixed(4)}"></i><b>${num(v)} ms</b></div>`
  return `<!doctype html>
<html lang="${t.lang}">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${t.title}</title><meta name="description" content="${f(t.desc)}">
<link rel="canonical" href="${site}${t.path}">${langs.map((l) => `<link rel="alternate" hreflang="${l.lang}" href="${site}${l.path}">`).join('')}<link rel="alternate" hreflang="x-default" href="${site}/">
<meta property="og:title" content="${t.title}"><meta property="og:description" content="${f(t.desc)}"><meta property="og:image" content="${site}/og.png"><meta property="og:url" content="${site}${t.path}"><meta property="og:type" content="website"><meta name="twitter:card" content="summary_large_image">
<meta name="author" content="Ozodbek Sobirjonovich"><link rel="author" href="${me}"><meta name="color-scheme" content="light dark"><meta name="theme-color" content="#1f7a4d">
<link rel="icon" href="/icon.svg"><link rel="stylesheet" href="/style.css">
<script type="application/ld+json">${ld(t, f)}</script>
</head>
<body>
<header><div class="w"><a class="mark" href="${t.path}">${logo.replace('<svg ', '<svg width="34" height="34" aria-hidden="true" ')}Dino</a><nav><a href="#how">${t.nav[0]}</a><a href="#numbers">${t.nav[1]}</a><a href="#connect">${t.nav[2]}</a><a href="${repo}">GitHub</a></nav><div class="langs">${langs.map((l) => `<a href="${l.path}" lang="${l.lang}" title="${l.name}"${l === t ? ' aria-current="page"' : ''}>${l.lang}</a>`).join('')}</div></div></header>
<main>
<section class="hero"><div class="w">${head}<div class="say"><h1>${t.h1}</h1><p>${f(t.sub)}</p><p class="go"><a class="main" id="get" href="#download" data-get="${t.get}" data-base="${repo}/releases/latest/download/">${t.all}</a><a href="#download">${t.all}</a></p><p class="small">${t.free}</p></div></div></section>

<section class="demo" id="demo"><div class="w"><h2>${t.demoH}</h2><p class="lead">${t.demoP}</p>
<div class="win"><div class="tabs" aria-hidden="true"><span>${t.form}</span><b>+</b></div>
<form id="sheet" autocomplete="off" data-values="${esc(JSON.stringify(values)).replace(/"/g, '&quot;')}">${t.labels.map((l, i) => `<label>${l}<input name="f${i}" autocomplete="off"></label>`).join('')}</form>
<div class="acts"><button id="fill" class="main">${t.fill}</button><button id="see">${t.see}</button><button id="empty">${t.empty}</button><p class="time" aria-live="polite"><b id="ms"></b><span id="on" hidden>${t.on}</span></p></div>
<div class="wire" data-slow="${t.slow}"><div><h3>${t.sent}</h3><pre id="sent" tabindex="0">${t.idle}</pre></div><div><h3>${t.got}</h3><pre id="got" tabindex="0"></pre></div></div></div></div></section>

<section id="how"><div class="w"><h2>${t.howH}</h2>${t.how.map(([h, p, c]) => `<div class="how"><div><h3>${h}</h3><p>${p}</p></div><pre tabindex="0">${esc(c)}</pre></div>`).join('')}</div></section>

<section id="numbers" class="tint"><div class="w"><h2>${t.numH}</h2><p class="lead">${f(t.numP)}</p>${n.speed.map(([a, b, x, y], i) => `<div class="race"><h3>${t.rows[i]}</h3>${bar('Dino', a, 'd')}${bar('Playwright MCP', b, '')}<p>${t.cols[3]}: ${big(x)} / ${big(y)} ${t.chars}</p></div>`).join('')}<p>${t.numNote}</p><dl><div><dt>${t.start}</dt><dd>${num(n.start)} s</dd></div><div><dt>${t.mem}</dt><dd>${n.own} MB</dd></div></dl></div></section>

<section id="connect"><div class="w"><h2>${t.conH}</h2><p class="lead">${t.conP}</p><div class="cmd"><code>claude mcp add --scope user dino -- dino mcp</code><button data-ok="${t.copied}">${t.copy}</button></div><p>${t.conOther} ${t.conPhone}</p><p>${t.safe}</p></div></section>

<section id="browser"><div class="w"><h2>${t.dayH}</h2><div class="day"><ul>${t.day.map((x) => `<li>${x}</li>`).join('')}</ul><figure><img src="/windows.webp" width="1024" height="720" alt="${t.shots[0]}" loading="lazy"><figcaption>${t.shots[0]}</figcaption></figure><figure class="phone"><img src="/android.webp" width="480" height="1040" alt="${t.shots[1]}" loading="lazy"><figcaption>${t.shots[1]}</figcaption></figure></div></div></section>

<section id="download" class="green"><div class="w"><h2>${f(t.getH)}</h2><div class="files">
<div><h3>Windows</h3>${get('Dino-Setup.exe', 'Dino-Setup.exe')}<p>${t.notes.win}</p></div>
<div><h3>macOS</h3>${get('Dino.dmg', 'Dino.dmg')}<p>${t.notes.mac}</p></div>
<div><h3>Linux</h3>${['deb', 'rpm', 'pkg.tar.zst'].map((k) => `<div class="pair">${get(`Dino-amd64.${k}`, `.${k} x86-64`)}${get(`Dino-arm64.${k}`, 'ARM64')}</div>`).join('')}<p>${t.notes.linux}</p></div>
<div><h3>Android</h3>${get('Dino.apk', 'Dino.apk')}<p>${t.notes.android}</p></div></div></div></section>

<section id="limits"><div class="w"><h2>${t.limH}</h2><ul class="lim">${t.lim.map((x) => `<li>${f(x)}</li>`).join('')}</ul></div></section>
</main>
<footer><div class="w"><a href="${me}" rel="author">${t.by}</a><a href="${repo}">${t.foot[0]}</a><a href="${repo}/blob/main/LICENSE">${t.foot[1]}</a></div></footer>
<script src="/main.js"></script>
</body></html>
`
}
for (const t of langs) out(t.path.slice(1) + 'index.html', page(t))
// The demo runs the page script of the browser itself. Only its way out is changed: the answers go to main.js, not to a browser.
const agent = read('../ui/agent.js'), door = /const door = [^\n]*/
if (!door.test(agent)) throw Error('ui/agent.js has no door any more')
out('agent.js', agent.replace(door, 'const door = W.dinoDemo').replace('/*ARGS*/', '"demo","_dino","demo",{}'))
out('icon.svg', logo)
out('llms.txt', `# Dino\n\n> ${langs[0].desc.replace('{exe}', n.exe)}\n\n- Site: ${site}/\n- Source and downloads: ${repo}\n- MCP server: run \`dino mcp\` (stdio). Tools: go, see, do, flows, tabs, inspect, logs, shot.\n- Developer: [Ozodbek Yusupov (Ozodbek Sobirjonovich)](${me})\n`)
out('robots.txt', `User-agent: *\nAllow: /\nSitemap: ${site}/sitemap.xml\n`)
out('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${langs.map((l) => `<url><loc>${site}${l.path}</loc></url>`).join('')}</urlset>\n`)
