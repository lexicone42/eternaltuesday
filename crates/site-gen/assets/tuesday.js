(function () {
  var btn = document.getElementById('play');
  var audio = document.getElementById('anthem-audio');
  var label = btn.querySelector('.anthem__label');
  var icon = btn.querySelector('.anthem__icon');
  if (!btn || !audio) return;

  function setPlaying(on) {
    document.body.setAttribute('data-state', on ? 'playing' : 'idle');
    btn.setAttribute('aria-pressed', String(on));
    label.textContent = on ? 'It is Tuesday' : 'Play the anthem';
    icon.textContent = on ? '⏸' : '▶'; // pause : play
  }

  btn.addEventListener('click', function () {
    if (audio.paused) {
      audio.play().then(function () { setPlaying(true); }).catch(function () {});
    } else {
      audio.pause();
      setPlaying(false);
    }
  });

  audio.addEventListener('pause', function () { setPlaying(false); });
  audio.addEventListener('play', function () { setPlaying(true); });
})();
