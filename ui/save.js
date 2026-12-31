
// Android only: its web view cannot save a file the page made itself (blob: or data:), so the page's own link hands it over.
;(() => {
  const ipc = window.ipc, F = window.fetch.bind(window), A = HTMLAnchorElement.prototype, click = A.click, send = A.dispatchEvent
  if (!ipc) return
  const say = ipc.postMessage.bind(ipc)
  const take = (href, name) => F(href).then(r => r.blob()).then(b => {
    const r = new FileReader()
    r.onload = () => say('file\n' + name.replace(/[\n\r]/g, ' ') + '\n' + b.type + '\n' + r.result)
    r.readAsDataURL(b)
  }).catch(() => {})
  const on = e => { const a = e.target.closest?.('a[download]'); if (a && !e.defaultPrevented && /^(blob|data):/.test(a.href)) { e.preventDefault(); take(a.href, a.download) } }
  addEventListener('click', on)
  // A link that was never put into the page does not bubble up to the window.
  const arm = a => { if (!a.isConnected) a.addEventListener('click', on, { once: true }) }
  A.click = function () { arm(this); return click.call(this) }
  A.dispatchEvent = function (e) { if (e?.type === 'click') arm(this); return send.call(this, e) }
})()
