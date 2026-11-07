/* The Table: session-aware landing. Reads the server session via /auth/token;
 * JWT claims are decoded for DISPLAY ONLY (authorization is server-side). */
(function () {
  var out = document.getElementById('who');
  var actions = document.getElementById('actions');

  function claims(jwt) {
    try {
      var p = jwt.split('.')[1].replace(/-/g, '+').replace(/_/g, '/');
      return JSON.parse(atob(p));
    } catch (e) { return {}; }
  }

  function esc(s) { var d = document.createElement('span'); d.textContent = s || ''; return d.innerHTML; }

  fetch('/auth/token', { credentials: 'include' })
    .then(function (r) { if (!r.ok) throw new Error('no session'); return r.json(); })
    .then(function (t) {
      var c = claims(t.id_token || t.idToken || '');
      var groups = c['cognito:groups'] || [];
      var slug = c['custom:characterSlug'];
      var isGm = groups.indexOf('gm') !== -1;
      var html = '<p class="who__line">Signed in as <strong>' + esc(c.email || c['cognito:username'] || 'someone') + '</strong></p>';
      html += '<p class="who__groups">' + groups.map(function (g) {
        return '<span class="rtag' + (g === 'gm' ? ' rtag--c' : '') + '">' + esc(g) + '</span>';
      }).join(' ') + '</p>';
      if (slug) {
        html += '<p class="who__line">Your character: <a href="/characters/' + esc(slug) + '">' + esc(slug) + '</a></p>';
      }
      if (isGm) {
        html += '<p class="who__gm">The DM chair is yours. Live sheets and the GM dashboard arrive with the next phase.</p>';
      }
      out.innerHTML = html;
      actions.innerHTML = '<button id="logout" class="btn-link">Sign out</button>';
      document.getElementById('logout').addEventListener('click', function () {
        // The handler's CSRF guard 403s any POST without this header; without
        // it the redirect below would just hide a session that never died.
        fetch('/auth/logout', { method: 'POST', credentials: 'include', headers: { 'X-L42-CSRF': '1' } })
          .then(function (r) {
            if (r.ok) { location.href = '/'; return; }
            out.innerHTML = '<p class="who__line">Sign out failed (' + r.status + '). Try again.</p>';
          })
          .catch(function () {
            out.innerHTML = '<p class="who__line">Sign out failed. Check your connection and try again.</p>';
          });
      });
    })
    .catch(function () {
      out.innerHTML = '<p class="who__line">You are not signed in.</p>';
      actions.innerHTML = '<a class="btn-link" href="/login">Enter the dark &rarr;</a>';
    });
})();
