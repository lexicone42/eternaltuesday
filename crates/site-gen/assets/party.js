// The Party: a link to /party#radek opens that card.
(function () {
  function open() {
    var id = location.hash.slice(1);
    var el = id && document.getElementById(id);
    if (el && el.tagName === 'DETAILS') { el.open = true; el.scrollIntoView(); }
  }
  open();
  window.addEventListener('hashchange', open);
})();
