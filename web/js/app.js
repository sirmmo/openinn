// Installing OpenInn as an app. Each ruleset is its own app, with its own name, icon and colours,
// opening at ./?game=<id>: this links the ruleset's manifest (manifest-<id>.webmanifest), icons
// and theme colour, registers the service worker (sw.js: the game plays offline) and offers
// "Install the app" in the menu. A plain script in the <head>, so that the right manifest is
// linked before the browser reads it. Inside another site's frame (Wavedash, itch.io) it
// registers nothing and offers nothing.
(function () {
  var APPS = {
    'dungeon-inn': { name: 'The Gilded Mimic', theme: '#17131f' },
    'slow-orbit': { name: 'The Slow Orbit', theme: '#080b17' },
    'village-inn': { name: 'The Wheatsheaf', theme: '#4a5f2e' },
  };
  var params = new URLSearchParams(location.search);
  var game = params.get('game') || 'dungeon-inn';
  var app = Object.prototype.hasOwnProperty.call(APPS, game) ? APPS[game] : null;
  var $ = function (s) { return document.querySelector(s); };

  if (app) {
    $('link[rel="manifest"]').href = 'manifest-' + game + '.webmanifest';
    $('link[rel="apple-touch-icon"]').href = 'icons/' + game + '/apple-touch-icon.png';
    $('link[rel="icon"]').href = 'icons/' + game + '/favicon-32.png';
    $('meta[name="theme-color"]').content = app.theme;
    $('meta[name="apple-mobile-web-app-title"]').content = app.name;
  } else {
    // A ruleset of your own: it plays, but there is no app to install for it.
    var m = $('link[rel="manifest"]');
    if (m) m.parentNode.removeChild(m);
  }

  var top = false;
  try { top = window.top === window; } catch (e) { /* a frame of another site */ }
  var web = /^https?:$/.test(location.protocol);
  if (top && web && 'serviceWorker' in navigator) {
    try {
      navigator.serviceWorker.register('sw.js').catch(function () { /* no offline play */ });
    } catch (e) { /* no offline play */ }
  }
  if (!top || !web || !app) return;

  var installed = function () {
    return matchMedia('(display-mode: standalone)').matches || navigator.standalone === true;
  };
  // iPhones and iPads have no install prompt; Safari's Share menu does it instead.
  var apple = /iphone|ipad|ipod/i.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
  var prompt = null;

  function show() {
    var item = document.getElementById('mInstall');
    var hint = document.getElementById('mInstallHint');
    var note = document.getElementById('installNote');
    if (!item) return;
    var can = !installed() && (prompt || apple);
    item.hidden = !(can && prompt);
    hint.hidden = !(can && !prompt);
    if (note) note.hidden = !can;
  }

  window.addEventListener('beforeinstallprompt', function (e) {
    e.preventDefault();
    prompt = e;
    show();
  });
  window.addEventListener('appinstalled', function () {
    prompt = null;
    show();
  });
  document.addEventListener('DOMContentLoaded', function () {
    document.getElementById('mInstall').addEventListener('click', function () {
      var p = prompt;
      prompt = null;
      document.getElementById('menu').hidden = true;
      if (!p) return show();
      p.prompt();
      p.userChoice.then(show, show);
    });
    show();
  });
})();
