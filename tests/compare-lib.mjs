// The same tasks with the plain Playwright library and Chrome, without MCP in between: node tests/compare-lib.mjs URL
// PLAYWRIGHT is the folder that holds playwright-core. It is started by tests/compare.py.
import { createRequire } from 'node:module'
const { chromium } = createRequire(process.env.PLAYWRIGHT + '/')('playwright-core')
const url = process.argv[2], mid = (l) => l.sort((a, b) => a - b)[l.length >> 1], ms = async (n, f) => { const t = []; for (let i = 0; i < n; i++) { const a = performance.now(); await f(i); t.push(performance.now() - a) } return +mid(t).toFixed(1) }
const start = await ms(5, async () => { const b = await chromium.launch({ channel: 'chrome' }), p = await b.newPage(); await p.goto(url + '/form'); await p.locator('body').ariaSnapshot(); await b.close() })
const b = await chromium.launch({ channel: 'chrome' }), p = await b.newPage()
await p.goto(url + '/form')
const each = await ms(11, async (r) => { for (let i = 0; i < 20; i++) await p.getByLabel(`Field ${i}`, { exact: true }).fill(`v${r}`) })
await p.goto(url + '/big')
const look = await ms(11, () => p.locator('body').ariaSnapshot())
console.log(JSON.stringify({ version: b.version(), start, each, look }))
await b.close()
