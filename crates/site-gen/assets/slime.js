// The Grand Slime: six snails, one bet, one void to contemplate.
(function () {
  var lanes = [].slice.call(document.querySelectorAll('.lane'));
  var go = document.getElementById('go');
  var again = document.getElementById('again');
  var thunder = document.getElementById('thunder');
  var call = document.getElementById('call');
  var purseEl = document.getElementById('purse');
  var recordEl = document.getElementById('record');
  if (!lanes.length || !go) return;

  var KEY = 'grand-slime';
  var state = { gp: 20, wins: 0, races: 0 };
  try { var saved = JSON.parse(localStorage.getItem(KEY) || 'null'); if (saved && typeof saved.gp === 'number') state = saved; } catch (e) {}
  function save() { try { localStorage.setItem(KEY, JSON.stringify(state)); } catch (e) {} }
  function show() {
    purseEl.textContent = state.gp;
    recordEl.textContent = (state.races ? (state.wins + ' of ' + state.races + ' bets came home') : 'no bets yet') +
      (state.gp < 0 ? ' \u00b7 Bramblecup is extending you credit. He writes that down too.' : '');
  }

  var picked = null, running = false, raf = null;
  lanes.forEach(function (lane) {
    lane.querySelector('.lane__pick').addEventListener('click', function () {
      if (running) return;
      picked = lane;
      lanes.forEach(function (l) { l.classList.toggle('lane--picked', l === lane); });
      call.textContent = '20 gp on ' + lane.getAttribute('data-name') + '. Bramblecup writes it down.';
      call.className = 'call';
      go.disabled = false;
    });
  });

  var LINES = [
    'The crowd is on its feet.', 'Bramblecup clutches his sash.', 'A sprite knight is shouting advice nobody asked for.',
    'Somebody has bet their house.', 'Gerald says nothing.', 'The stump itself seems to lean in.'
  ];

  function glitter(snail) {
    var g = document.createElement('span');
    g.className = 'glitter';
    g.style.left = (Math.random() * 10) + 'px';
    g.style.top = (12 + Math.random() * 12) + 'px';
    snail.appendChild(g);
    setTimeout(function () { if (g.parentNode) g.parentNode.removeChild(g); }, 900);
  }

  function run() {
    if (!picked || running) return;
    running = true; go.disabled = true; again.hidden = true;
    thunder.disabled = true;
    state.gp -= 20; save(); show();
    var course = document.querySelector('.course');
    var finish = course.clientWidth - 4.5 * 16 - 60;
    var start = lanes[0].querySelector('.snail').offsetLeft;
    var thundered = thunder.checked;
    var racers = lanes.map(function (lane) {
      var el = lane.querySelector('.snail');
      var gloom = el.classList.contains('snail--gloom');
      el.classList.toggle('snail--thunder', gloom && thundered);
      el.classList.remove('snail--void');
      return { lane: lane, el: el, x: start, gloom: gloom, pause: 0, speed: 0.8 + Math.random() * 0.2 };
    });
    var t0 = null, lastLine = 0, winner = null;
    function frame(ts) {
      if (t0 === null) t0 = ts;
      racers.forEach(function (r) {
        if (winner) return;
        if (r.pause > 0) { r.pause -= 16; if (r.pause <= 0) r.el.classList.remove('snail--void'); return; }
        var v = r.speed * (0.6 + Math.random() * 0.9);
        if (r.gloom) {
          // Contemplates the void. Then remembers it is fast.
          if (Math.random() < 0.006) { r.pause = 400 + Math.random() * 600; r.el.classList.add('snail--void'); return; }
          v *= thundered ? 1.6 : 1.3;
          if (thundered && Math.random() < 0.35) glitter(r.el);
        }
        r.x += v;
        r.el.style.left = r.x + 'px';
        if (r.x >= finish && !winner) winner = r;
      });
      if (ts - lastLine > 2200) { lastLine = ts; call.textContent = LINES[Math.floor(Math.random() * LINES.length)]; }
      if (!winner) { raf = requestAnimationFrame(frame); return; }
      finish_(winner);
    }
    raf = requestAnimationFrame(frame);
  }

  function finish_(w) {
    running = false; state.races += 1;
    var name = w.lane.getAttribute('data-name');
    var mine = w.lane === picked;
    if (mine) { state.gp += 40; state.wins += 1; }
    save(); show();
    if (w.gloom) {
      call.textContent = 'Against all reasonable expectations, ' + name + ' won the Grand Slime.' + (mine ? ' Bramblecup pays out, grimacing.' : ' You bet on the wrong snail.');
    } else {
      call.textContent = name + ' takes it.' + (mine ? ' Bramblecup pays out, grimacing.' : ' Gloom Slaad contemplates the void. The void, it is said, contemplates back.');
    }
    call.className = mine ? 'call call--win' : 'call';
    again.hidden = false; thunder.disabled = false;
  }

  function reset() {
    lanes.forEach(function (lane) {
      var el = lane.querySelector('.snail');
      el.style.left = ''; el.classList.remove('snail--void', 'snail--thunder');
    });
    again.hidden = true; go.disabled = !picked;
    call.textContent = picked ? 'Same snail? Bramblecup raises an eyebrow.' : 'Pick a snail. Twenty gold says you are wrong.';
    call.className = 'call';
  }

  go.addEventListener('click', run);
  again.addEventListener('click', reset);
  show();
  call.textContent = 'Pick a snail. Twenty gold says you are wrong.';
})();
