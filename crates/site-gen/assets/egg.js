(function () {
  var audio = document.getElementById('egg-audio');
  var frame = document.querySelector('.ehead__portrait[data-egg]');
  if (!audio || !frame) return;
  frame.addEventListener('click', function () {
    if (audio.paused) {
      audio.currentTime = 0;
      audio.play().then(function () { frame.setAttribute('data-egg-on', ''); }).catch(function () {});
    } else {
      audio.pause();
      frame.removeAttribute('data-egg-on');
    }
  });
  audio.addEventListener('ended', function () { frame.removeAttribute('data-egg-on'); });
})();
(function () {
  var frame = document.querySelector('.ehead__portrait[data-trick="roll"]');
  if (!frame) return;
  frame.addEventListener('click', function () {
    if (frame.classList.contains('rolling')) return;
    frame.classList.add('rolling');
  });
  frame.addEventListener('animationend', function () { frame.classList.remove('rolling'); });
})();
