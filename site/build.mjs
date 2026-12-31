// Builds the pages in three languages, the live demo and everything search engines and AI read, into public/.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import langs, { tools } from './text.mjs'
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8')
const n = JSON.parse(read('numbers.json')), hosts = read('../src/hosts.txt').split('\n').filter((l) => l && l[0] !== '#' && !l.endsWith('.localhost'))
const site = 'https://dinobrowser.web.app', repo = 'https://github.com/ozodbekyusupoff/dino', file = (f) => `${repo}/releases/latest/download/${f}`
const me = 'https://ozodbeksobirjonovich.uz', by = { '@id': `${me}/#person` }, app = { '@id': `${site}/#app` }
const out = (p, s) => { const f = new URL('public/' + p, import.meta.url); mkdirSync(new URL('.', f), { recursive: true }); writeFileSync(f, s) }
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;'), plain = (s) => s.replace(/<[^>]+>/g, '')
const logo = read('../ui/dino.svg').trim(), living = read('../ui/tabs.js').match(/const DINO = '(.*)'/)[1]
const values = ['Ada', 'Lovelace', 'Analytical Engines', 'ada@example.com', '+44 20 7946 0000', 'St James’s Square', '12', 'London', 'Westminster', 'United Kingdom', 'SW1Y 4JH', 'Brass gears', '40 mm', 'Bronze', '250', 'Tuesday', 'By hand', 'For the engine', 'NOTE-G', 'Ring twice']
const paths = ['', 'mcp/', 'compare/', 'download/', 'privacy/'], colors = ['', 'blue', 'violet', 'clay', 'stone']
const [batch, single, look] = n.speed

function kit(t) {
  const num = (x) => { const s = String(x).replace(/\B(?=(\d{3})+$)/g, x > 9999 ? (t.lang === 'en' ? ',' : ' ') : ''); return t.lang === 'en' ? s : s.replace('.', ',') }
  const vars = { ver: n.ver, exe: num(n.exe), mac: n.mac, pw: n.pw, date: n.date, chrome: n.chrome, start: num((n.start[0] / 1000).toFixed(1)), fps: n.fps, own: n.own, hosts: hosts.length, a: num(batch[0]), b: num(batch[1]), spd: num(n.speedometer[0]), spc: num(n.speedometer[1]), dl: `${t.path}download/`, sum: file('SHA256SUMS.txt') }
  return { num, f: (s) => s.replace(/\{(\w+)\}/g, (m, k) => vars[k] ?? m) }
}
const cmd = (t, s) => `<div class="cmd"><pre tabindex="0"><code>${esc(s)}</code></pre><button data-ok="${t.copied}">${t.copy}</button></div>`
const add = 'claude mcp add --scope user dino -- dino mcp', config = '{\n  "mcpServers": {\n    "dino": { "command": "dino", "args": ["mcp"] }\n  }\n}'

function files(t) {
  const { num } = kit(t), get = (k, name) => `<a class="get" href="${file(k)}"><b>${name}</b><span>${num(n.files[k])} ${t.size}</span></a>`
  const box = (name, links, note) => `<div><h3>${name}</h3>${links}<p>${note}</p></div>`
  return `<div class="files">${box('Windows', get('Dino-Setup.exe', 'Dino-Setup.exe'), t.notes.win)}${box('macOS', get('Dino.dmg', 'Dino.dmg'), t.notes.mac)}${box('Linux', ['deb', 'rpm', 'pkg.tar.zst'].map((k) => `<div class="pair">${get(`Dino-amd64.${k}`, `.${k} x86-64`)}${get(`Dino-arm64.${k}`, 'ARM64')}</div>`).join(''), t.notes.linux)}${box('Android', get('Dino.apk', 'Dino.apk'), t.notes.android)}</div>`
}
const faq = (t) => { const { f } = kit(t); return `<section id="faq"><div class="w side"><h2>${t.faqH}</h2><div class="faq">${t.faq.map(([q, a]) => `<h3>${q}</h3><p>${f(a)}</p>`).join('')}</div></div></section>` }
// Bars share one scale inside a row; the script plays them back slowly.
const race = (t) => { const { num } = kit(t); return [[batch[0], n.lib.each, batch[1]], [look[0], n.lib.look, look[1]]].map((r, i) => `<div class="race"><h3>${t.rows[i]}</h3>${r.map((v, k) => `<div class="bar${k ? '' : ' own'}"><span>${t.who[k]}</span><i style="--v:${(v / Math.max(...r)).toFixed(4)};--t:${Math.round(v * 40)}ms"></i><b>${num(v)} ms</b></div>`).join('')}</div>`).join('') }
const shot = (t, name, alt, w = 1280, h = 800) => `<img src="/${name}-${t.lang}.webp" width="${w}" height="${h}" alt="${esc(alt)}" loading="lazy">`

const bodies = {
  '': (t) => { const { f } = kit(t); return `
<section class="hero"><div class="w"><div class="say"><h1>${t.h1}</h1><p>${f(t.sub)}</p><p class="go"><a class="main" id="get" href="${t.path}download/" data-get="${t.get}" data-base="${repo}/releases/latest/download/">${t.all}</a><a href="${t.path}download/">${t.all}</a></p><p class="small">${t.free}</p></div><div class="alive" id="dino">${living}</div></div>
<div class="w"><div class="win" id="demo" data-slow="${esc(t.demo.slow)}" data-look="${t.demo.look}" data-act="${t.demo.act}" data-start="${t.demo.start}" data-done="${t.demo.done}">
<form id="sheet" autocomplete="off" aria-label="${t.demo.page}" data-values="${esc(JSON.stringify(values))}">${t.labels.map((l, i) => `<label>${l}<input name="f${i}" autocomplete="off" style="--i:${i}"></label>`).join('')}</form>
<aside><h2>${t.demo.panel}</h2><ol id="log" aria-live="polite"></ol><pre id="sees" tabindex="0" hidden></pre><p class="acts"><button id="again">${t.demo.again}</button><button id="see">${t.demo.see}</button></p></aside></div><p class="note">${t.demo.note}</p></div></section>
<section id="numbers"><div class="w"><h2>${t.numH}</h2><p class="lead">${f(t.numP)}</p>${race(t)}<p class="acts"><button id="play">${t.play}</button><a href="${t.path}compare/">${t.numMore}</a></p>
<dl class="facts">${t.facts.map(([v, d]) => `<div><dt>${d}</dt><dd>${f(v)}</dd></div>`).join('')}</dl></div></section>
<section class="day"><div class="w"><h2>${t.dayH}</h2>
<div class="big"><div><h3>${t.day[2][0]}</h3><p>${t.day[2][1]}</p></div>${shot(t, 'start', t.day[2][0])}</div>
<div class="two"><div>${shot(t, 'palette', t.day[0][0], 1280, 720)}<h3>${t.day[0][0]}</h3><p>${t.day[0][1]}</p></div><div>${shot(t, 'tabs', t.day[1][0], 1280, 720)}<h3>${t.day[1][0]}</h3><p>${t.day[1][1]}</p></div></div>
<div class="quiet"><div><h3>${t.day[3][0]}</h3><p>${f(t.day[3][1])}</p></div><p aria-hidden="true">${hosts.slice(0, 26).map((h) => `<s>${h}</s>`).join(' ')}</p></div></div></section>
<section class="look"><div class="w"><h2>${t.lookH}</h2><div class="colors">${t.colors.map((c, i) => `<button data-c="${colors[i]}" aria-pressed="${!i}"><i></i>${c}</button>`).join('')}</div></div></section>
<section id="how"><div class="w"><h2>${t.howH}</h2>${t.how.map(([h, p, c]) => `<div class="how"><div><h3>${h}</h3><p>${p}</p></div><pre tabindex="0">${esc(c)}</pre></div>`).join('')}</div></section>
<section id="connect" class="deep"><div class="w"><h2>${t.conH}</h2>${cmd(t, add)}<p class="lead">${t.conP}</p><p>${t.safe}</p><p><a href="${t.path}mcp/">${t.conMore}</a></p></div></section>
${faq(t)}
<section id="download"><div class="w"><h2>${f(t.getH)}</h2>${files(t)}</div></section>` },

  'mcp/': (t) => { const m = t.mcp, { f } = kit(t); return `
<section class="top"><div class="w"><h1>${m.h1}</h1><p class="lead">${m.lead}</p></div></section>
<section><div class="w"><ol class="steps">${m.steps.map(([h, p], i) => `<li><h2>${h}</h2><p>${f(p)}</p>${i === 1 ? cmd(t, add) + cmd(t, config) : ''}</li>`).join('')}</ol></div></section>
<section><div class="w"><h2>${m.toolsH}</h2><dl class="tools">${tools.map((x, i) => `<div><dt><code>${x}</code></dt><dd>${m.tools[i]}</dd></div>`).join('')}</dl></div></section>
<section><div class="w side"><h2>${m.moreH}</h2><ul>${[t.safe, ...m.more].map((x) => `<li>${x}</li>`).join('')}</ul></div></section>` },

  'compare/': (t) => { const v = t.vs, { f, num } = kit(t), ms = (x) => x == null ? '–' : `${num(x)} ms`
    const rows = [[batch[0], batch[1], null], [single[0], single[1], n.lib.each], [look[0], look[1], n.lib.look], n.start].map((r) => r.map((x) => `<td${x != null && x === Math.min(...r.filter((y) => y != null)) ? ' class="best"' : ''}>${ms(x)}</td>`).join(''))
    rows.push(`<td class="best">${num(look[2])} ${v.chars}</td><td>${num(look[3])} ${v.chars}</td><td>–</td>`)
    return `
<section class="top"><div class="w"><h1>${v.h1}</h1><p class="lead">${f(v.lead)}</p></div></section>
<section><div class="w"><div class="scroll" tabindex="0"><table><thead><tr>${v.cols.map((c) => `<th scope="col">${c}</th>`).join('')}</tr></thead><tbody>${rows.map((r, i) => `<tr><th scope="row">${v.rows[i]}</th>${r}</tr>`).join('')}</tbody></table></div><p>${v.note}</p></div></section>
<section><div class="w side"><h2>${v.speedH}</h2><p class="lead">${f(v.speed)}</p></div></section>
<section><div class="w"><h2>${v.pickH}</h2><div class="two text"><p>${v.dino}</p><p>${v.pw}</p></div></div></section>` },

  'download/': (t) => { const d = t.dl, { f } = kit(t), list = (l) => `<ul>${l.map((x) => `<li>${x}</li>`).join('')}</ul>`; return `
<section class="top"><div class="w"><h1>${f(d.h1)}</h1><p class="lead">${d.lead}</p></div></section>
<section><div class="w">${files(t)}</div></section>
<section><div class="w two text"><div><h2>${f(d.newH)}</h2>${list(d.news)}</div><div><h2>${d.limH}</h2>${list(d.lim)}<h2>${d.sumH}</h2><p>${f(d.sum)}</p></div></div></section>` },

  'privacy/': (t) => { const p = t.pr, { f } = kit(t); return `
<section class="top"><div class="w"><h1>${p.h1}</h1><p class="lead">${p.lead}</p></div></section>
<section><div class="w read">${p.items.map(([h, x]) => `<h2>${h}</h2><p>${f(x)}</p>`).join('')}</div></section>` },
}
const head = (t, p) => p === '' ? t : { 'mcp/': t.mcp, 'compare/': t.vs, 'download/': t.dl, 'privacy/': t.pr }[p]

function ld(t, p) {
  const { f } = kit(t), h = head(t, p), url = site + t.path + p, g = [
    { '@type': 'WebSite', '@id': `${site}/#website`, url: `${site}/`, name: 'Dino', alternateName: ['Dino Browser', 'Dino brauzeri'], inLanguage: langs.map((l) => l.lang), creator: by },
    { '@type': 'WebPage', '@id': url, url, name: h.title, description: f(h.desc), inLanguage: t.lang, isPartOf: { '@id': `${site}/#website` }, about: app, dateModified: n.date },
    { '@type': 'SoftwareApplication', ...app, name: 'Dino', alternateName: 'Dino Browser', url: `${site}/`, description: f(t.desc), applicationCategory: 'BrowserApplication', operatingSystem: 'Windows 10, Windows 11, macOS 12+, Linux, Android 8+', softwareVersion: n.ver, fileSize: `${n.exe} MB`, downloadUrl: `${site}${t.path}download/`, releaseNotes: `${repo}/releases/tag/v${n.ver}`, screenshot: `${site}/start-${t.lang}.webp`, image: `${site}/og.png`, license: 'https://opensource.org/license/mit', isAccessibleForFree: true, featureList: t.dl.news, sameAs: [repo], offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' }, creator: by },
    { '@type': 'Person', ...by, name: 'Ozodbek Yusupov', alternateName: ['Ozodbek Sobirjonovich', 'Ozodbek Yusupoff'], url: me }]
  if (p) g.push({ '@type': 'BreadcrumbList', itemListElement: [['Dino', site + t.path], [h.h1 && f(h.h1), url]].map(([name, item], i) => ({ '@type': 'ListItem', position: i + 1, name, item })) })
  else g.push({ '@type': 'FAQPage', '@id': `${url}#faq`, inLanguage: t.lang, mainEntity: t.faq.map(([q, a]) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: f(a) } })) })
  if (p === 'mcp/') g.push({ '@type': 'HowTo', name: h.h1, step: h.steps.map(([name, text]) => ({ '@type': 'HowToStep', name, text: plain(f(text)) })) })
  return JSON.stringify({ '@context': 'https://schema.org', '@graph': g }).replace(/</g, '\\u003c')
}

function page(t, p) {
  const { f } = kit(t), h = head(t, p), url = site + t.path + p, title = f(h.title), desc = esc(f(h.desc))
  return `<!doctype html>
<html lang="${t.lang}">
<head>
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>${title}</title><meta name="description" content="${desc}">
<link rel="canonical" href="${url}">${langs.map((l) => `<link rel="alternate" hreflang="${l.lang}" href="${site}${l.path}${p}">`).join('')}<link rel="alternate" hreflang="x-default" href="${site}/${p}">
<meta name="robots" content="index,follow,max-image-preview:large,max-snippet:-1"><meta property="og:site_name" content="Dino"><meta property="og:locale" content="${{ en: 'en_US', ru: 'ru_RU', uz: 'uz_UZ' }[t.lang]}"><meta property="og:title" content="${title}"><meta property="og:description" content="${desc}"><meta property="og:image" content="${site}/og.png"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:alt" content="${esc(t.h1)}"><meta property="og:url" content="${url}"><meta property="og:type" content="website"><meta name="twitter:card" content="summary_large_image">
<meta name="author" content="Ozodbek Sobirjonovich"><link rel="author" href="${me}"><meta name="theme-color" content="#d9e4db" media="(prefers-color-scheme: light)"><meta name="theme-color" content="#0c1410" media="(prefers-color-scheme: dark)">
<link rel="icon" href="/icon.svg"><link rel="preload" href="/onest-latin.woff2" as="font" type="font/woff2" crossorigin><link rel="stylesheet" href="/style.css"><script src="/theme.js"></script>
<script type="application/ld+json">${ld(t, p)}</script>
</head>
<body>
<header><div class="w"><nav aria-label="Dino"><a class="mark" href="${t.path}"${p ? '' : ' aria-current="page"'}>${logo.replace('<svg ', '<svg width="22" height="22" aria-hidden="true" ')}Dino</a>${paths.slice(1).map((q, i) => `<a href="${t.path}${q}"${q === p ? ' aria-current="page"' : ''}>${t.menu[i]}</a>`).join('')}</nav><div class="langs">${langs.map((l) => `<a href="${l.path}${p}" lang="${l.lang}" hreflang="${l.lang}" title="${l.name}"${l === t ? ' aria-current="true"' : ''}>${l.lang}</a>`).join('')}</div></div></header>
<main>${bodies[p](t)}
</main>
<footer><div class="w"><a href="${me}" rel="author">${t.by}</a><a href="${repo}">${t.foot[0]}</a><a href="${repo}/blob/main/LICENSE">${t.foot[1]}</a></div></footer>
<script src="/main.js" defer></script>
</body></html>
`
}
for (const t of langs) for (const p of paths) out(t.path.slice(1) + p + 'index.html', page(t, p))
out('404.html', page(langs[0], '').replace(/<main>[\s\S]*<\/main>/, `<main><section class="top"><div class="w"><h1>404</h1><p class="lead"><a href="/">Dino</a></p></div></section></main>`).replace(/<link rel="(canonical|alternate)"[^>]*>/g, '').replace('index,follow', 'noindex').replace(/<script type="application\/ld\+json">.*<\/script>\n/, ''))

// The colours come from the program itself. There a script sets .dark; here the system's choice is enough.
const tokens = read('../ui/dino.css').split('\n').filter((l) => /^(:root|\.dark)/.test(l)), dark = tokens.filter((l) => l[0] === '.').map((l) => l.replace('.dark', ':root'))
const moves = read('../ui/dino.css').split('\n').filter((l) => /^(\.dino|@keyframes (lid|jaw))/.test(l))
out('style.css', [...tokens.filter((l) => l[0] === ':'), `@media (prefers-color-scheme:dark){${dark.join('')}}`, ...moves, read('style.css')].join('\n'))

// The demo runs the page script of the browser itself. Only its way out is changed: the answers go to main.js, not to a browser.
const agent = read('../ui/agent.js'), door = /const door = [^\n]*/
if (!door.test(agent)) throw Error('ui/agent.js has no door any more')
out('agent.js', agent.replace(door, 'const door = W.dinoDemo').replace('/*ARGS*/', '"demo","_dino","demo",{}'))
out('icon.svg', logo)
out('version.json', JSON.stringify({ version: n.ver }) + '\n')

const en = langs[0], { f } = kit(en), abs = (s) => plain(s.replace(/<a href="([^"]+)">([^<]+)<\/a>/g, (_, u, x) => `[${x}](${u[0] === '/' ? site + u : u})`).replace(/<\/?code>/g, '`'))
const about = `# Dino\n\n> ${f(en.desc)}\n\n`
out('llms.txt', `${about}${paths.map((p) => `- [${f(head(en, p).title)}](${site}/${p}): ${f(head(en, p).desc)}`).join('\n')}\n- [Everything in one file](${site}/llms-full.txt)\n- [Source code and releases](${repo})\n- Languages: ${langs.map((l) => `[${l.name}](${site}${l.path})`).join(', ')}\n- Developer: [Ozodbek Yusupov (Ozodbek Sobirjonovich)](${me})\n`)
out('llms-full.txt', `${about}Version ${n.ver}, ${n.date}. Licence MIT. Developer: Ozodbek Yusupov (Ozodbek Sobirjonovich), ${me}\n\n## Connect\n\n${plain(en.conP)}\n\n\`\`\`\n${add}\n\`\`\`\n\n\`\`\`json\n${config}\n\`\`\`\n\n${en.safe}\n\n## MCP tools\n\n${tools.map((x, i) => `- \`${x}\`: ${en.mcp.tools[i]}`).join('\n')}\n\n${en.mcp.more.map((x) => `- ${abs(x)}`).join('\n')}\n\n## Measured\n\n${f(en.vs.lead)}\n\n| ${en.vs.cols.join(' | ')} |\n|---|---|---|---|\n${[[batch[0], batch[1], '–'], [single[0], single[1], n.lib.each], [look[0], look[1], n.lib.look], n.start].map((r, i) => `| ${en.vs.rows[i]} | ${r.map((x) => typeof x === 'number' ? `${x} ms` : x).join(' | ')} |`).join('\n')}\n| ${en.vs.rows[4]} | ${look[2]} characters | ${look[3]} characters | – |\n\n${abs(en.vs.note)}\n\n${f(en.vs.speed)}\n\n${en.vs.dino}\n\n${en.vs.pw}\n\n## Questions\n\n${en.faq.map(([q, a]) => `### ${q}\n\n${f(a)}`).join('\n\n')}\n\n## Download\n\n${Object.entries(n.files).map(([k, v]) => `- [${k}](${file(k)}), ${v} MB`).join('\n')}\n\n${Object.values(en.notes).map((x) => `- ${x}`).join('\n')}\n\n## New in ${n.ver}\n\n${en.dl.news.map((x) => `- ${x}`).join('\n')}\n\n## Limits\n\n${en.dl.lim.map((x) => `- ${x}`).join('\n')}\n\n## Privacy\n\n${en.pr.items.map(([h, x]) => `- ${h}: ${f(x)}`).join('\n')}\n`)
// Every reader is welcome, the AI ones by name: some of them look for their own line.
out('robots.txt', `User-agent: *\nAllow: /\n\n${['GPTBot', 'OAI-SearchBot', 'ChatGPT-User', 'ClaudeBot', 'Claude-SearchBot', 'Claude-User', 'PerplexityBot', 'Perplexity-User', 'Google-Extended', 'Applebot-Extended', 'CCBot'].map((b) => `User-agent: ${b}`).join('\n')}\nAllow: /\n\nSitemap: ${site}/sitemap.xml\n`)
out('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${paths.flatMap((p) => langs.map((t) => `<url><loc>${site}${t.path}${p}</loc><lastmod>${n.date}</lastmod>${langs.map((l) => `<xhtml:link rel="alternate" hreflang="${l.lang}" href="${site}${l.path}${p}"/>`).join('')}</url>`)).join('\n')}\n</urlset>\n`)
