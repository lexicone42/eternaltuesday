(function () {
  var thoughts = [
    'You seem troubled. I have catalogued forty-seven ways to help.',
    'I detect no evil in you. Refreshing, at this depth.',
    'I float, therefore I am. Lawfully.',
    'Please do not eat me. I am, I am told, an acquired taste.',
    'The tabby cat is not what she appears. Few things are, here.',
    'Look beyond the surface. The ugly thing may save you.',
    'Five hundred gold is a lot. I am, respectfully, worth it.',
    'I signed the contract. It was the lawful thing to do.',
    'I glow red near evil. I am glowing a little now. No pressure.',
    'The Green remembers. The Green always remembers.',
    'I was compiled from source. It felt lawful.'
  ];
  var flumph = document.getElementById('flumph');
  var detect = document.getElementById('detect');
  var thought = document.getElementById('thought');
  var body = document.body;
  var i = -1;

  function speak() {
    i = (i + 1) % thoughts.length;
    thought.textContent = '“' + thoughts[i] + '”';
    thought.classList.remove('pulse');
    void thought.offsetWidth;
    thought.classList.add('pulse');
  }

  flumph.addEventListener('click', speak);

  detect.addEventListener('click', function () {
    var evil = body.getAttribute('data-mood') !== 'evil';
    body.setAttribute('data-mood', evil ? 'evil' : 'calm');
    detect.textContent = evil ? 'Stand down' : 'Detect evil';
    thought.textContent = evil
      ? '“Ah. Yes. There it is. Glowing red now. Very calm about it.”'
      : '“All clear. Comparatively.”';
    thought.classList.remove('pulse'); void thought.offsetWidth; thought.classList.add('pulse');
  });
})();
