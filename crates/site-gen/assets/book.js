/* The comic reader: arrow keys and PageUp/PageDown turn the page. */
(function () {
  var pages = [].slice.call(document.querySelectorAll('.book__page'));
  if (!pages.length) return;
  function current() {
    var y = window.scrollY + 8, i = 0;
    pages.forEach(function (p, k) { if (p.offsetTop <= y) i = k; });
    return i;
  }
  function go(i) {
    var p = pages[Math.max(0, Math.min(i, pages.length - 1))];
    if (p) p.scrollIntoView({ behavior: 'smooth', block: 'start' });
  }
  addEventListener('keydown', function (e) {
    if (e.altKey || e.ctrlKey || e.metaKey) return;
    if (e.key === 'ArrowRight' || e.key === 'PageDown') { go(current() + 1); e.preventDefault(); }
    if (e.key === 'ArrowLeft' || e.key === 'PageUp') { go(current() - 1); e.preventDefault(); }
  });
})();
