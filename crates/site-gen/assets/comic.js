/* The episode, drawn — fills the session's storyboard frames from the
   flumph's dream journal. The frames and captions are static (the
   chronicle's own words); only the pictures arrive at runtime, so a freshly
   drawn book appears without a site rebuild. Stays hidden until at least
   one panel exists. */
(async () => {
  const book = document.getElementById('comic');
  if (!book) return;
  const episode = Number(book.dataset.episode);
  let entries = [];
  try {
    const r = await fetch('/conjured/manifest.json', { cache: 'no-cache' });
    if (r.ok) entries = await r.json();
  } catch (e) { /* undrawn */ }
  if (!Array.isArray(entries)) return;
  // Newest drawing of each panel wins: a redraw replaces, never duplicates.
  const latest = new Map();
  for (const e of entries) {
    const c = e && e.comic;
    if (!c || c.episode !== episode || typeof e.key !== 'string') continue;
    if (!/^conjured\/[\w-]+\.webp$/.test(e.key)) continue;
    const prev = latest.get(c.panel);
    if (!prev || (e.at || 0) > (prev.at || 0)) latest.set(c.panel, e);
  }
  if (!latest.size) return;
  let drawn = 0;
  book.querySelectorAll('[data-panel]').forEach(li => {
    const e = latest.get(Number(li.dataset.panel));
    if (!e) return;
    const img = li.querySelector('img');
    const frame = li.querySelector('.comic__frame');
    img.src = '/' + e.key;
    frame.href = '/' + e.key;
    li.classList.add('comic__panel--drawn');
    drawn++;
  });
  if (drawn) book.hidden = false;
})();
