// The Grand Slime: six snails, one lap of the green, one void to contemplate.
(function () {
  var course = document.getElementById('course');
  var picks = [].slice.call(document.querySelectorAll('.tote__pick'));
  var snails = [].slice.call(document.querySelectorAll('.snail'));
  var go = document.getElementById('go');
  var again = document.getElementById('again');
  var thunder = document.getElementById('thunder');
  var call = document.getElementById('call');
  var purseEl = document.getElementById('purse');
  var recordEl = document.getElementById('record');
  if (!course || !picks.length || !go) return;

  var KEY = 'grand-slime';
  var state = { gp: 20, wins: 0, races: 0 };
  try { var saved = JSON.parse(localStorage.getItem(KEY) || 'null'); if (saved && typeof saved.gp === 'number') state = saved; } catch (e) {}
  function save() { try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (e) {} }
  function show() {
    purseEl.textContent = state.gp;
    recordEl.textContent = (state.races ? (state.wins + ' of ' + state.races + ' bets came home') : 'no bets yet') +
      (state.gp < 0 ? ' \u00b7 Bramblecup is extending you credit. He writes that down too.' : '');
  }

  // Lanes are concentric ellipses; lane 0 is the outside. The start and
  // finish is the ribbon at the top; a race is one clockwise lap.
  var START = -Math.PI / 2, LAP = Math.PI * 2;
  function lane(i) { var k = 0.455 - i * 0.055; return { a: k, b: k }; }
  function place(snail, i, theta) {
    var W = course.clientWidth, H = course.clientHeight, L = lane(i);
    var x = W / 2 + L.a * W * Math.cos(theta), y = H / 2 + L.b * H * Math.sin(theta);
    var ang = Math.atan2(L.b * H * Math.cos(theta), -L.a * W * Math.sin(theta)) * 180 / Math.PI;
    var left = Math.cos(ang * Math.PI / 180) < 0;
    snail.style.transform = 'translate(' + x.toFixed(1) + 'px,' + y.toFixed(1) + 'px) rotate(' + (left ? ang + 180 : ang).toFixed(1) + 'deg)' + (left ? ' scaleX(-1)' : '');
  }
  var racers = snails.map(function (el, i) { return { el: el, i: i, name: el.getAttribute('data-name'), gloom: el.classList.contains('snail--gloom'), theta: START, pause: 0, speed: 1 }; });
  function reset() {
    racers.forEach(function (r) { r.theta = START; r.pause = 0; r.el.classList.remove('snail--void', 'snail--thunder'); place(r.el, r.i, r.theta); });
    again.hidden = true; go.disabled = !picked;
    call.textContent = picked ? 'Same snail? Bramblecup raises an eyebrow.' : 'Pick a snail. Twenty gold says you are wrong.';
    call.className = 'call';
  }
  window.addEventListener('resize', function () { racers.forEach(function (r) { place(r.el, r.i, r.theta); }); });

  var picked = null, running = false;
  picks.forEach(function (btn) {
    btn.addEventListener('click', function () {
      if (running) return;
      picked = btn.getAttribute('data-name');
      picks.forEach(function (b) { b.setAttribute('aria-pressed', b === btn ? 'true' : 'false'); });
      call.textContent = '20 gp on ' + picked + '. Bramblecup writes it down.';
      call.className = 'call';
      go.disabled = false;
    });
  });

  var LINES = [
    'The crowd is on its feet.', 'Bramblecup clutches his sash.', 'A sprite knight is shouting advice nobody asked for.',
    'Somebody has bet their house.', 'Gerald says nothing.', 'The stump itself seems to lean in.', 'GO! GO! GO!'
  ];
  function glitter(snail) {
    var g = document.createElement('span');
    g.className = 'glitter';
    g.style.left = (2 + Math.random() * 8) + 'px';
    g.style.top = (8 + Math.random() * 10) + 'px';
    snail.appendChild(g);
    setTimeout(function () { if (g.parentNode) g.parentNode.removeChild(g); }, 900);
  }

  function run() {
    if (!picked || running) return;
    running = true; go.disabled = true; again.hidden = true; thunder.disabled = true;
    state.gp -= 20; save(); show();
    var thundered = thunder.checked;
    racers.forEach(function (r) {
      r.theta = START; r.pause = 0; r.speed = 0.0115 + Math.random() * 0.003;
      r.el.classList.toggle('snail--thunder', r.gloom && thundered);
      r.el.classList.remove('snail--void');
    });
    var lastLine = 0, winner = null, last = null;
    function frame(ts) {
      var dt = last === null ? 16 : Math.min(40, ts - last); last = ts;
      racers.forEach(function (r) {
        if (winner) return;
        if (r.pause > 0) { r.pause -= dt; if (r.pause <= 0) r.el.classList.remove('snail--void'); return; }
        var v = r.speed * (0.6 + Math.random() * 0.9) * (dt / 16);
        if (r.gloom) {
          if (Math.random() < 0.009) { r.pause = 450 + Math.random() * 600; r.el.classList.add('snail--void'); return; }
          v *= thundered ? 1.34 : 1.18;
          if (thundered && Math.random() < 0.35) glitter(r.el);
        }
        r.theta += v;
        place(r.el, r.i, r.theta);
        if (r.theta >= START + LAP && !winner) winner = r;
      });
      if (ts - lastLine > 2200) { lastLine = ts; call.textContent = LINES[Math.floor(Math.random() * LINES.length)]; }
      if (!winner) { requestAnimationFrame(frame); return; }
      finish(winner);
    }
    requestAnimationFrame(frame);
  }

  function finish(w) {
    running = false; state.races += 1;
    var mine = w.name === picked;
    if (mine) { state.gp += 40; state.wins += 1; }
    save(); show();
    if (w.gloom) {
      call.textContent = 'Against all reasonable expectations, ' + w.name + ' won the Grand Slime.' + (mine ? ' Bramblecup pays out, grimacing.' : ' You bet on the wrong snail.');
    } else {
      call.textContent = w.name + ' takes it.' + (mine ? ' Bramblecup pays out, grimacing.' : ' Gloom Slaad contemplates the void. The void, it is said, contemplates back.');
    }
    call.className = mine ? 'call call--win' : 'call';
    again.hidden = false; thunder.disabled = false;
  }

  go.addEventListener('click', run);
  again.addEventListener('click', reset);
  show();
  reset();
})();
