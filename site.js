(function () {
  var root = document.documentElement;
  function setLang(l) {
    root.setAttribute('data-lang', l);
    root.setAttribute('lang', l === 'pt' ? 'pt-BR' : 'en');
    document.querySelectorAll('.lang button').forEach(function (b) {
      b.classList.toggle('on', b.dataset.set === l);
    });
    try { localStorage.setItem('dragonize-lang', l); } catch (e) {}
  }
  var saved = null;
  try { saved = localStorage.getItem('dragonize-lang'); } catch (e) {}
  setLang(saved || ((navigator.language || '').toLowerCase().indexOf('pt') === 0 ? 'pt' : 'en'));
  document.querySelectorAll('.lang button').forEach(function (b) {
    b.addEventListener('click', function () { setLang(b.dataset.set); });
  });

  var menu = document.getElementById('menuBtn'), nav = document.querySelector('.nav');
  menu.addEventListener('click', function () {
    var open = nav.classList.toggle('open');
    menu.setAttribute('aria-expanded', open);
  });
  nav.querySelectorAll('a').forEach(function (a) {
    a.addEventListener('click', function () {
      nav.classList.remove('open');
      menu.setAttribute('aria-expanded', 'false');
    });
  });

  var img = document.getElementById('shotImg'), cap = document.getElementById('shotCap');
  document.querySelectorAll('#shotTabs button').forEach(function (b) {
    b.addEventListener('click', function () {
      document.querySelectorAll('#shotTabs button').forEach(function (x) { x.classList.remove('on'); });
      b.classList.add('on');
      img.src = 'img/' + b.dataset.img;
      document.getElementById('shotLink').href = 'img/' + b.dataset.img;
      cap.textContent = b.dataset.cap;
    });
  });

  // The download links point at releases/latest, so they never go stale on their own. This
  // only fills in the version and the file size, and leaves whatever the page already says
  // if GitHub cannot be reached, which is why the markup carries a real version and not a
  // placeholder.
  var marks = document.querySelectorAll('[data-latest]');
  if (marks.length && window.fetch) {
    fetch('https://api.github.com/repos/vitormoreiradesenvolvedor/dragonize/releases/latest', {
      headers: { Accept: 'application/vnd.github+json' }
    }).then(function (r) {
      return r.ok ? r.json() : Promise.reject(r.status);
    }).then(function (rel) {
      var appimage = (rel.assets || []).filter(function (a) {
        return /\.AppImage$/i.test(a.name || '');
      })[0];
      marks.forEach(function (m) {
        if (m.dataset.latest === 'tag' && rel.tag_name) {
          m.textContent = rel.tag_name;
        }
        if (m.dataset.latest === 'size' && appimage) {
          m.textContent = (appimage.size / 1048576).toFixed(1) + ' MB';
        }
      });
    }).catch(function () {});
  }

  document.querySelectorAll('.code .copy').forEach(function (btn) {
    btn.addEventListener('click', function () {
      var text = btn.parentNode.firstChild.textContent.trim();
      navigator.clipboard.writeText(text).then(function () {
        btn.textContent = 'ok';
        setTimeout(function () { btn.textContent = 'copy'; }, 1200);
      });
    });
  });
})();
