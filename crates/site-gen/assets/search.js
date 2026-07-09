/* Site-wide search: fetches the build-time index once, filters as you type. */
(function () {
  var q = document.getElementById('q');
  var results = document.getElementById('results');
  var count = document.getElementById('count');
  var index = null;

  fetch('/search-index.json')
    .then(function (r) { return r.json(); })
    .then(function (data) { index = data; apply(); });

  function esc(s) {
    var d = document.createElement('span');
    d.textContent = s;
    return d.innerHTML;
  }

  function apply() {
    if (!index) return;
    var term = q.value.trim().toLowerCase();
    if (term.length < 2) {
      results.innerHTML = '';
      count.textContent = index.length + ' pages indexed — type to search';
      return;
    }
    var hits = [];
    for (var i = 0; i < index.length && hits.length < 50; i++) {
      var e = index[i];
      var inTitle = e.title.toLowerCase().indexOf(term) !== -1;
      var inText = e.text.toLowerCase().indexOf(term) !== -1;
      if (inTitle || inText) hits.push({ e: e, rank: inTitle ? 0 : 1 });
    }
    hits.sort(function (a, b) { return a.rank - b.rank; });
    count.textContent = hits.length + (hits.length === 50 ? '+' : '') + ' results';
    results.innerHTML = hits.map(function (h) {
      return '<li class="row"><a class="row__link" href="' + h.e.path + '">'
        + '<span class="row__body"><span class="row__name">' + esc(h.e.title) + '</span>'
        + '<span class="row__desc">' + esc(h.e.text.slice(0, 120)) + '</span></span>'
        + '<span class="rtag">' + esc(h.e.kind) + '</span></a></li>';
    }).join('');
  }

  q.addEventListener('input', apply);
  q.focus();
})();
