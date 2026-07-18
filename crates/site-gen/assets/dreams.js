/* The Flumph's Dream Journal — hidden gallery of every /conjure. */
function esc(s){return String(s==null?'':s).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));}
(async () => {
  const grid = document.getElementById('dreams');
  let entries = [];
  try {
    const r = await fetch('/conjured/manifest.json', { cache: 'no-cache' });
    if (r.ok) entries = await r.json();
  } catch (e) { /* no dreams yet */ }
  if (!entries.length) {
    grid.innerHTML = '<p class="note">The flumph has not dreamt yet. It will.</p>';
    return;
  }
  entries.sort((a, b) => (b.at || 0) - (a.at || 0));
  grid.innerHTML = entries.map(e => {
    const when = e.at ? new Date(e.at * 1000).toLocaleDateString(undefined, { month: 'short', day: 'numeric' }) : '';
    return `<figure class="dream">
      <a href="/${esc(e.key)}"><img loading="lazy" src="/${esc(e.key)}" alt="${esc(e.scene)}"></a>
      <figcaption class="dream__cap">
        <span class="dream__scene">${esc(e.scene)}</span>
        <span class="dream__meta">${esc(e.style)} · dreamt for ${esc((e.who||'').split('@')[0])}${when ? ' · ' + when : ''}</span>
      </figcaption>
    </figure>`;
  }).join('');
})();
