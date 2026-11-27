/* The wardrobe: outfit sheets the table has asked the bot for arrive from
   the flumph's dream journal at runtime, so a freshly drawn variant shows on
   the character's page with no site rebuild. */
(async () => {
  const list = document.querySelector('.sheets__wardrobe[data-slug]');
  if (!list) return;
  const slug = list.dataset.slug;
  let entries = [];
  try {
    const r = await fetch('/conjured/manifest.json', { cache: 'no-cache' });
    if (r.ok) entries = await r.json();
  } catch (e) { /* nothing drawn yet */ }
  if (!Array.isArray(entries)) return;
  const esc = s => String(s == null ? '' : s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const mine = entries.filter(e => e && e.sheet && e.sheet.slug === slug && typeof e.key === 'string' && /^conjured\/[\w-]+\.webp$/.test(e.key))
    .sort((a, b) => (a.at || 0) - (b.at || 0));
  if (!mine.length) return;
  for (const e of mine) {
    const li = document.createElement('li');
    const label = esc(e.sheet.variant || 'a look');
    li.innerHTML = `<figure class="sheets__item"><a href="/${esc(e.key)}"><img src="/${esc(e.key)}" alt="${label} sheet" loading="lazy" decoding="async" width="1536" height="1024"></a><figcaption class="sheets__cap"><span class="sheets__label sheets__label--wardrobe">${label}</span><span class="sheets__note">asked for at the table</span></figcaption></figure>`;
    list.appendChild(li);
  }
  const section = list.closest('.sheets');
  if (section) section.hidden = false;
})();
