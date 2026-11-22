// The Party: one card showing at a time, chosen by the tabs or the hash.
// Without this script every card is on the page, which is the print view.
(function () {
  var tabs = [].slice.call(document.querySelectorAll('.deck__tab'));
  var cards = [].slice.call(document.querySelectorAll('.tcards > .tcard'));
  if (!tabs.length || !cards.length) return;
  function show(id) {
    if (!cards.some(function (c) { return c.id === id; })) id = cards[0].id;
    cards.forEach(function (c) { c.hidden = c.id !== id; });
    tabs.forEach(function (t) {
      var on = t.getAttribute('href') === '#' + id;
      t.classList.toggle('deck__tab--on', on);
      if (on) t.setAttribute('aria-current', 'true'); else t.removeAttribute('aria-current');
    });
  }
  tabs.forEach(function (t) {
    t.addEventListener('click', function (e) {
      e.preventDefault();
      var id = t.getAttribute('href').slice(1);
      if (history.replaceState) history.replaceState(null, '', '#' + id); else location.hash = id;
      show(id);
    });
  });
  window.addEventListener('hashchange', function () { show(location.hash.slice(1)); });
  document.addEventListener('keydown', function (e) {
    if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
    if (/input|textarea|select/i.test((document.activeElement || {}).tagName || '')) return;
    var i = 0;
    cards.forEach(function (c, k) { if (!c.hidden) i = k; });
    var n = (i + (e.key === 'ArrowRight' ? 1 : -1) + cards.length) % cards.length;
    if (history.replaceState) history.replaceState(null, '', '#' + cards[n].id);
    show(cards[n].id);
  });
  show(location.hash.slice(1));
})();
