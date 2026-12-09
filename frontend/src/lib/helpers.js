export const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]))
/** escape, then allow **bold** only — safe for v-html */
export const md = (s) => esc(s).replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
export const PALETTE = ['#3b34c9', '#ea580c', '#0891b2', '#c026d3', '#059669', '#db2777', '#ca8a04', '#475569']
export const hash = (s) => [...String(s)].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7)
export const initials = (n) => String(n || '?').split(/\s+/).map((w) => w[0]).slice(0, 2).join('').toUpperCase()
export const avatarColor = (id) => PALETTE[hash(id) % PALETTE.length]
export const fmtDate = (d) => new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' }).format(new Date(d))
export const ago = (t) => { const d = Math.round((Date.now() - t) / 864e5); return d <= 0 ? 'today' : d === 1 ? 'yesterday' : d < 14 ? d + ' d ago' : Math.round(d / 7) + ' wk ago' }
export const thumbStyle = (s, a = 28) => { const h = hash(s) % 360; return `background:linear-gradient(135deg,hsl(${h} 60% 32%),hsl(${(h + a) % 360} 70% 48%))` }
export const imdb = (m) => 'https://www.imdb.com/find/?q=' + encodeURIComponent(m.title + (m.year ? ' ' + m.year : ''))
export const first = (name) => String(name || '').split(' ')[0]
export const signed = (n) => (n >= 0 ? '+' : '−') + Math.abs(n)
