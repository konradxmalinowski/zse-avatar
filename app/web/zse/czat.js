// Text chat with the avatar: POST /zse/chat, same answers as the talking avatar (FAQ, knowledge base, LLM checks).
// URL options: ?embed=1 (no top bar, for an <iframe> on the school website), ?server=https://host:8010
(() => {
  const $ = (id) => document.getElementById(id);
  const q = new URLSearchParams(location.search);
  if (q.get('embed') === '1') document.body.classList.add('embed');
  const AVATAR_NAME = 'Konrad';  // keep in sync with app.js
  // ?server= is honoured only for the page's own origin or an origin listed in <meta name="zse-allowed-servers"
  // content="https://a,https://b"> (empty by default); anything else falls back to the same origin.
  const BASE = (() => {
    const raw = q.get('server');
    if (!raw) return '';
    let origin = '';
    try { const u = new URL(raw, location.href); if (/^https?:$/.test(u.protocol)) origin = u.origin; } catch (e) { /* invalid URL */ }
    const meta = document.querySelector('meta[name="zse-allowed-servers"]');
    const allowed = ((meta && meta.content) || '').split(',').map((s) => s.trim().replace(/\/+$/, '')).filter(Boolean);
    if (origin && (origin === location.origin || allowed.includes(origin))) return origin === location.origin ? '' : origin;
    console.warn('Ignoring ?server=: origin not allowed, using the page origin.');
    return '';
  })();
  const SUGGESTIONS = ['Jakie kierunki mogę wybrać?', 'Kim był Stanisław Staszic?', 'Jak się zapisać do szkoły?',
                       'Czym zajmuje się technik robotyk?', 'Czy są wyjazdy za granicę?', 'Kiedy jest Dzień Patrona?'];
  let prev = '', first = true, busy = false;

  function add(kind, text) {
    const el = document.createElement('div');
    el.className = 'msg ' + kind;
    el.textContent = text;
    $('log').appendChild(el);
    $('log').scrollTop = $('log').scrollHeight;
    return el;
  }

  async function ask(text) {
    text = (text || '').trim();
    if (!text || busy) return;
    busy = true; $('send').disabled = true;
    add('user', text);
    const typing = add('bot', '');
    typing.innerHTML = '<span class="typing" aria-label="' + AVATAR_NAME + ' pisze"><i></i><i></i><i></i></span>';
    try {
      const r = await fetch(BASE + '/zse/chat', {
        method: 'POST', headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ text, prev, first }),
      });
      const data = await r.json().catch(() => ({}));
      if (!r.ok || !data.answer) throw new Error(data.error || 'Serwer nie odpowiada.');
      typing.textContent = data.answer;
      prev = text; first = false;
    } catch (e) {
      typing.remove();
      add('sys', (e && e.message) || 'Nie udało się połączyć. Spróbuj ponownie za chwilę.');
    } finally {
      busy = false; $('send').disabled = false;
      $('log').scrollTop = $('log').scrollHeight;
    }
  }

  SUGGESTIONS.forEach((s) => {
    const b = document.createElement('button');
    b.type = 'button'; b.className = 'chip'; b.textContent = s;
    b.onclick = () => ask(s);
    $('chips').appendChild(b);
  });
  $('form').onsubmit = (e) => { e.preventDefault(); const t = $('input').value; $('input').value = ''; ask(t); };
  // same greeting as the talking avatar (config.GREETING)
  add('bot', 'Cześć! Jestem ' + AVATAR_NAME + ', wirtualny ambasador Zespołu Szkół Elektronicznych imienia Stanisława Staszica ' +
             'w Zduńskiej Woli. Zapytaj mnie o kierunki, rekrutację albo życie szkoły, a chętnie odpowiem.');
  $('input').focus({ preventScroll: true });
})();
