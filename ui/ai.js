// The list of what an AI does. One line per call; a line gets its time when the call ends.
'use strict'
const aiBox = el('ol', 'log'), aiRows = new Map()
const aiWipe = () => { aiBox.textContent = ''; aiRows.clear(); if ($('none')) $('none').hidden = false }
aiBox.setAttribute('aria-live', 'polite')
function ai(list) {
  for (const c of list) {
    let r = aiRows.get(c.n)
    if (!r) { aiRows.set(c.n, r = el('li')); r.append(icon(I[c.tool] || I.eye), el('b', '', T['ai_' + c.tool] || c.tool), el('time')); if (c.text) r.append(el('p', '', c.text)); aiBox.prepend(r) }
    r.className = c.ms == null ? 'now' : c.why ? 'bad' : ''
    r.children[2].textContent = c.ms == null ? '…' : c.ms < 1000 ? Math.max(1, Math.round(c.ms)) + ' ms' : (c.ms / 1000).toFixed(1) + ' s'
    r.title = new Date(c.at * 1000).toLocaleTimeString()
    if (c.why && !r.querySelector('.why')) r.append(el('p', 'why', c.why))
  }
  while (aiBox.children.length > 200) { const l = aiBox.lastChild; for (const [n, r] of aiRows) if (r === l) aiRows.delete(n); l.remove() }
  const none = document.getElementById('none')
  if (none) none.hidden = aiBox.children.length > 0
}
