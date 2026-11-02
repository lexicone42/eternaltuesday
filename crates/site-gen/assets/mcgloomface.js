(function () {
  var form = document.getElementById('petition');
  var input = document.getElementById('petitioner');
  var cert = document.getElementById('cert');
  var who = document.getElementById('cert-who');
  var styled = document.getElementById('cert-styled');
  var house = document.getElementById('cert-house');
  var ruling = document.getElementById('cert-ruling');
  var stamp = document.getElementById('stamp');
  var copy = document.getElementById('cert-copy');
  if (!form || !input || !cert) return;

  var GLOOM = ['Dreary', 'Mopey', 'Sullen', 'Morose', 'Dismal', 'Grim', 'Woeful', 'Bleak', 'Glum',
    'Brooding', 'Dour', 'Weary', 'Murky', 'Somber', 'Forlorn', 'Sulky', 'Ominous', 'Doleful',
    'Drizzly', 'Wistful', 'Lugubrious', 'Crestfallen'];
  var FACE = ['Gloom', 'Dread', 'Sorrow', 'Mope', 'Dusk', 'Frown', 'Sigh', 'Drizzle', 'Shadow',
    'Grumble', 'Fog', 'Mourn', 'Scowl', 'Murk'];
  var SPARK = ['Sparkly', 'Glimmer', 'Twinkle', 'Shimmer', 'Dazzle', 'Glitter'];
  var TWILIGHT = ['Twilight', 'Gloaming', 'Dusklight', 'Afterglow'];
  var DECLINE = [
    'Insufficiently dour. Resubmit on a Tuesday.',
    'The committee detected a smile. Petition held in abeyance.',
    'Name contains ambient optimism. Please have it removed and reapply.',
    'Prior contract on file. See Clause 7(c).',
    'Alliteration incompatible with house style.'
  ];

  // FNV-1a over the lowercased, squashed name: the same petitioner always
  // receives the same ruling, so the certificate can be shared with a straight face.
  function hash(s) {
    var h = 0x811c9dc5;
    for (var i = 0; i < s.length; i++) {
      h ^= s.charCodeAt(i);
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    return h;
  }
  function pick(list, n) { return list[n % list.length]; }

  function rule(name) {
    var key = name.toLowerCase().replace(/[^a-z0-9]+/g, '');
    var h = hash(key);
    var a = (h >>> 0) % 1000, b = (h >>> 8) % 1000, c = (h >>> 16) % 1000, d = (h >>> 24) % 1000;
    if (key === 'sparkly' || key === 'sparklymctwilight') {
      return { ok: true, first: 'Sparkly', last: 'McTwilight', note: 'Already on the register. The committee declines to reconsider; twilight is gloom with ambitions.' };
    }
    if (key === 'doom' || key === 'gloomy' || key === 'doommcgloomface' || key === 'gloomymcgloomface') {
      return { ok: true, first: name.replace(/\s*mc.*$/i, ''), last: 'McGloomface', note: 'Founding member. Petition unnecessary, but the committee appreciates the gesture.' };
    }
    if (a % 11 === 0) {
      return { ok: false, first: name, last: '', note: pick(DECLINE, b) };
    }
    if (c % 7 === 0) {
      return { ok: true, first: pick(SPARK, d), last: 'Mc' + pick(TWILIGHT, b), note: 'Admitted under the Sparkly Dispensation (Session II). Surname pending ratification.' };
    }
    return { ok: true, first: pick(GLOOM, b), last: 'Mc' + pick(FACE, c) + 'face', note: 'Admitted. The applicant is reminded that the dark is a lifestyle, not a mood.' };
  }

  function render(name) {
    var r = rule(name);
    who.textContent = name;
    styled.textContent = r.ok ? (r.first + ' ' + r.last) : name;
    house.textContent = !r.ok ? 'of no house, as yet'
      : r.last === 'McGloomface' || r.last.indexOf('face') > 0 ? 'of House McGloomface'
      : 'of House McGloomface, Twilight annex';
    ruling.textContent = r.note;
    stamp.textContent = r.ok ? 'Admitted' : 'Declined';
    stamp.className = 'stamp' + (r.ok ? ' stamp--admitted' : '');
    cert.hidden = false;
    cert.classList.remove('is-stamped');
    void cert.offsetWidth; // restart the stamp animation on resubmission
    cert.classList.add('is-stamped');
    copy.dataset.text = r.ok
      ? 'Be it known that ' + name + ' is henceforth styled ' + r.first + ' ' + r.last + ', ' + house.textContent + '. — ' + r.note
      : 'The petition of ' + name + ' is DECLINED. ' + r.note;
    copy.textContent = 'Copy the ruling';
  }

  form.addEventListener('submit', function (ev) {
    ev.preventDefault();
    var name = input.value.trim().slice(0, 48);
    if (!name) { input.focus(); return; }
    render(name);
    try { history.replaceState(null, '', '#' + encodeURIComponent(name)); } catch (e) {}
  });

  copy.addEventListener('click', function () {
    var text = copy.dataset.text || '';
    if (!text || !navigator.clipboard) return;
    navigator.clipboard.writeText(text).then(function () {
      copy.textContent = 'Copied';
    }).catch(function () {});
  });

  // A shared link carries the petitioner in the fragment.
  var frag = decodeURIComponent((location.hash || '').slice(1)).trim();
  if (frag) { input.value = frag.slice(0, 48); render(input.value); }
})();
