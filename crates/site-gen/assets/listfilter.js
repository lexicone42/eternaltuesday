/* Shared list filter for the spellbook and glossary indexes.
 * Filters .row elements by data-name (search) and any data-* selects
 * marked with [data-filter]. */
(function () {
  var q = document.getElementById('q');
  var filters = Array.prototype.slice.call(document.querySelectorAll('select[data-filter]'));
  var rows = Array.prototype.slice.call(document.querySelectorAll('.row'));
  var count = document.getElementById('count');
  var empty = document.getElementById('empty');
  var noun = count ? count.getAttribute('data-noun') || 'items' : 'items';
  var nounOne = noun.replace(/s$/, '');
  function apply() {
    var term = q.value.trim().toLowerCase();
    var shown = 0;
    rows.forEach(function (r) {
      var ok = !term || r.getAttribute('data-name').indexOf(term) !== -1;
      filters.forEach(function (f) {
        var v = f.value;
        if (ok && v) ok = r.getAttribute('data-' + f.getAttribute('data-filter')) === v;
      });
      r.hidden = !ok;
      if (ok) shown++;
    });
    count.textContent = shown + ' ' + (shown === 1 ? nounOne : noun);
    empty.hidden = shown !== 0;
  }
  [q].concat(filters).forEach(function (el) { el.addEventListener('input', apply); });
})();
