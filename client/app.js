/* Padrs – client tablette. JavaScript ES5 volontairement (Safari d'iOS 9.3) : pas de let/const, flèches, classes ni fetch. */
(function () {
  'use strict';

  var TOKEN_KEY = 'padrs.token';
  var ws = null, config = null, authed = false, current = 'home', stack = [];
  var cells = {};            // id -> { el, cell, update(v), tick() }
  var state = {};            // id -> dernière valeur reçue du PC
  var local = {};            // états purement locaux (minuteur, pomodoro)
  var lastMsg = 0, retryTimer = null, digits = '', pairBusy = false;
  var DAYS = ['dimanche', 'lundi', 'mardi', 'mercredi', 'jeudi', 'vendredi', 'samedi'];
  var MONTHS = ['janvier', 'février', 'mars', 'avril', 'mai', 'juin', 'juillet', 'août', 'septembre', 'octobre', 'novembre', 'décembre'];

  function $(id) { return document.getElementById(id); }
  function mk(tag, cls, html) { var e = document.createElement(tag); if (cls) { e.className = cls; } if (html !== undefined) { e.innerHTML = html; } return e; }
  function esc(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;'); }
  function pad2(n) { return (n < 10 ? '0' : '') + n; }
  function fmtTime(sec) { sec = Math.max(0, Math.floor(sec)); return Math.floor(sec / 60) + ':' + pad2(sec % 60); }
  function addCls(e, c) { e.classList.add(c); }
  function rmCls(e, c) { e.classList.remove(c); }
  function clamp01(v) { return Math.max(0, Math.min(1, v)); }

  /* ---------- Icônes ---------- */
  function setIcon(e, spec) {
    e.innerHTML = '';
    e.style.webkitMaskImage = ''; e.style.maskImage = ''; e.style.backgroundColor = ''; e.style.backgroundImage = '';
    if (!spec) { return; }
    var i = spec.indexOf(':'), kind = i < 0 ? 'tabler' : spec.substring(0, i), val = i < 0 ? spec : spec.substring(i + 1);
    if (kind === 'emoji') { e.style.backgroundColor = 'transparent'; e.style.fontSize = '40px'; e.style.lineHeight = '44px'; e.textContent = val; return; }
    if (kind === 'tabler') { var m = 'url("/icons/' + encodeURIComponent(val) + '.svg")'; e.style.webkitMaskImage = m; e.style.maskImage = m; return; }
    var url = kind === 'img' ? '/img?name=' + encodeURIComponent(val) : '/appicon?id=' + encodeURIComponent(val);
    e.style.backgroundColor = 'transparent';
    e.style.backgroundImage = 'url("' + url + '")';
    e.style.backgroundSize = 'contain'; e.style.backgroundRepeat = 'no-repeat'; e.style.backgroundPosition = 'center';
  }
  function icon(spec, cls) { var e = mk('span', 'ic ' + (cls || '')); setIcon(e, spec); return e; }
  function hydrateIcons() {
    var list = document.querySelectorAll('[data-i]');
    for (var i = 0; i < list.length; i++) { setIcon(list[i], list[i].getAttribute('data-i')); }
  }

  /* ---------- Toucher : touchstart/touchend, sans délai de clic ---------- */
  var lastTouch = 0;
  function onTap(e, fn) {
    var sx = 0, sy = 0, moved = false, active = false;
    e.addEventListener('touchstart', function (ev) {
      var t = ev.touches[0]; sx = t.clientX; sy = t.clientY; moved = false; active = true; addCls(e, 'down');
    }, false);
    e.addEventListener('touchmove', function (ev) {
      var t = ev.touches[0]; if (Math.abs(t.clientX - sx) > 12 || Math.abs(t.clientY - sy) > 12) { moved = true; rmCls(e, 'down'); }
    }, false);
    e.addEventListener('touchend', function (ev) {
      rmCls(e, 'down'); lastTouch = Date.now();
      if (active && !moved) { ev.preventDefault(); fn(ev); }
      active = false;
    }, false);
    e.addEventListener('touchcancel', function () { rmCls(e, 'down'); active = false; }, false);
    e.addEventListener('click', function (ev) { if (Date.now() - lastTouch > 600) { fn(ev); } }, false);
  }
  // Pas de défilement ni de rebond de la page.
  document.addEventListener('touchmove', function (ev) { ev.preventDefault(); }, false);

  /* ---------- Réseau ---------- */
  function send(obj) { if (ws && ws.readyState === 1) { ws.send(JSON.stringify(obj)); } }
  function setChip(ok, text) { var c = $('chip'); c.className = 'chip' + (ok ? '' : ' off'); $('chip-text').textContent = text; }
  function deviceName() {
    var ua = navigator.userAgent;
    if (/iPad/.test(ua)) { return 'iPad'; }
    if (/iPhone/.test(ua)) { return 'iPhone'; }
    if (/Android/.test(ua)) { return 'Tablette Android'; }
    return 'Navigateur';
  }
  function connect() {
    if (ws && (ws.readyState === 0 || ws.readyState === 1)) { return; }
    clearTimeout(retryTimer);
    var s;
    try { s = new WebSocket('ws://' + location.host + '/ws'); } catch (e) { retry(); return; }
    ws = s; authed = false;
    s.onopen = function () { lastMsg = Date.now(); };
    s.onmessage = function (ev) { lastMsg = Date.now(); var m; try { m = JSON.parse(ev.data); } catch (e) { return; } handle(m); };
    s.onclose = function () { if (ws === s) { ws = null; authed = false; setChip(false, 'Reconnexion…'); retry(); } };
    s.onerror = function () { try { s.close(); } catch (e) { } };
  }
  function retry() { clearTimeout(retryTimer); retryTimer = setTimeout(connect, 1500); }

  function handle(m) {
    var tok;
    switch (m.t) {
      case 'need_auth':
        tok = null; try { tok = localStorage.getItem(TOKEN_KEY); } catch (e) { }
        if (tok) { send({ t: 'auth', token: tok }); } else { showPair(); }
        break;
      case 'auth_ok':
        authed = true; hide('pair'); hide('boot'); show('main'); setChip(true, 'Connecté · ' + location.hostname);
        send({ t: 'view', page: current }); break;
      case 'paired':
        try { localStorage.setItem(TOKEN_KEY, m.token); } catch (e) { }
        pairBusy = false; send({ t: 'auth', token: m.token }); break;
      case 'denied':
        pairBusy = false;
        if (m.reason === 'token') { try { localStorage.removeItem(TOKEN_KEY); } catch (e) { } showPair(); }
        else { pairError(m.reason); digits = ''; drawDigits(); }
        break;
      case 'config':
        config = m.config; applyTheme();
        if (!config.pages[current]) { current = 'home'; stack = []; }
        render(); break;
      case 'state': mergeState(m.values); break;
      case 'toast': toast(m.text, m.error); break;
    }
  }
  function hide(id) { addCls($(id), 'hidden'); }
  function show(id) { rmCls($(id), 'hidden'); }

  /* ---------- Appairage ---------- */
  function showPair() { hide('main'); hide('boot'); show('pair'); digits = ''; pairBusy = false; drawDigits(); setPairText(); }
  function setPairText(msg, err) {
    var p = $('pair-msg');
    p.className = 'fine' + (err ? ' err' : '');
    p.textContent = msg || 'Le code change toutes les 5 minutes et ne sert qu’une fois. Une fois appairée, la tablette se reconnecte toute seule.';
  }
  function pairError(reason) {
    setPairText(reason === 'blocked' ? 'Trop d’essais. Réessayez dans 5 minutes.' : 'Code incorrect ou expiré. Vérifiez le code affiché sur le PC.', true);
  }
  function drawDigits() {
    var h = '';
    for (var i = 0; i < 6; i++) { h += '<i class="' + (i === digits.length ? 'cur' : '') + '">' + (digits.charAt(i) || '') + '</i>'; }
    $('digits').innerHTML = h;
  }
  function buildKeypad() {
    var kp = $('keypad'), keys = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '', '0', 'del'];
    for (var i = 0; i < keys.length; i++) {
      (function (k) {
        var b = mk('button');
        if (k === '') { b.style.visibility = 'hidden'; }
        else if (k === 'del') { b.appendChild(icon('backspace', '')); }
        else { b.textContent = k; }
        if (k !== '') {
          onTap(b, function () {
            if (pairBusy) { return; }
            if (k === 'del') { digits = digits.substring(0, digits.length - 1); setPairText(); }
            else if (digits.length < 6) { digits += k; }
            drawDigits();
            if (digits.length === 6) { pairBusy = true; send({ t: 'pair', code: digits, name: deviceName() }); }
          });
        }
        kp.appendChild(b);
      })(keys[i]);
    }
  }

  /* ---------- Thème ---------- */
  function applyTheme() {
    var b = document.body, t = config.theme || 'points';
    b.className = 'theme-' + (t === 'custom' ? 'points' : t);
    var names = ['bg', 'card', 'text', 'muted', 'accent'], css = ['--bg', '--card', '--text', '--muted', '--accent'];
    for (var i = 0; i < names.length; i++) {
      if (t === 'custom' && config.custom_theme && config.custom_theme[names[i]]) { b.style.setProperty(css[i], config.custom_theme[names[i]]); }
      else { b.style.removeProperty(css[i]); }
    }
    if (t === 'custom') {
      b.style.backgroundColor = config.custom_theme.bg; b.style.color = config.custom_theme.text;
      b.style.setProperty('--accent-bg', 'rgba(255,255,255,0.10)');
    } else { b.style.backgroundColor = ''; b.style.color = ''; b.style.removeProperty('--accent-bg'); }
  }

  /* ---------- Navigation et rendu ---------- */
  function go(page) { stack.push(current); current = page; render(); send({ t: 'view', page: current }); }
  function goBack() {
    if (stack.length) { current = stack.pop(); } else { var p = config.pages[current]; current = (p && p.parent) || 'home'; }
    render(); send({ t: 'view', page: current });
  }

  function render() {
    if (!config) { return; }
    var page = config.pages[current]; if (!page) { current = 'home'; page = config.pages.home; }
    $('title').textContent = page.name;
    var hasParent = current !== 'home';
    $('back').className = 'back' + (hasParent ? '' : ' hidden');
    var parent = hasParent ? config.pages[page.parent || 'home'] : null;
    $('back-label').textContent = parent ? parent.name : 'Accueil';
    $('crumb').textContent = hasParent ? (parent ? parent.name + ' / ' : '') + page.name : '';
    var grid = $('grid'); grid.innerHTML = ''; cells = {};
    var n = Math.max(1, page.screens || 1), i, c, scrs = [];
    for (i = 0; i < page.cells.length; i++) { n = Math.max(n, (page.cells[i].screen || 0) + 1); }
    if (screenPage !== current) { screenPage = current; screenIdx = 0; }
    screenCount = n; if (screenIdx > n - 1) { screenIdx = n - 1; }
    var track = mk('div', ''); track.id = 'track'; grid.appendChild(track);
    for (i = 0; i < n; i++) { var sc = mk('div', 'scr'); track.appendChild(sc); scrs.push(sc); }
    for (i = 0; i < page.cells.length; i++) {
      c = page.cells[i]; var sz = c.size || [1, 1];
      var id = current + ':' + i, built = buildCell(c, id);
      built.el.setAttribute('data-x', c.pos[0]); built.el.setAttribute('data-y', c.pos[1]);
      built.el.setAttribute('data-w', sz[0]); built.el.setAttribute('data-h', sz[1]);
      cells[id] = built; scrs[c.screen || 0].appendChild(built.el);
      if (state[id] !== undefined && built.update) { built.update(state[id]); }
    }
    var dots = $('dots'); dots.innerHTML = '';
    if (n > 1) { for (i = 0; i < n; i++) { dots.appendChild(mk('i')); } }
    layout(); tick();
  }
  var screenIdx = 0, screenCount = 1, screenPage = null;
  var hideTimer = null;
  function showScreen(drag) {
    var W = $('grid').clientWidth, scrs = $('grid').querySelectorAll('.scr'), dots = $('dots').children, i;
    clearTimeout(hideTimer);
    for (i = 0; i < scrs.length; i++) {
      var st = scrs[i].style, x = (i - screenIdx) * W + (drag || 0), tr = 'translate3d(' + x + 'px,0,0)';
      st.display = Math.abs(i - screenIdx) <= 1 ? 'block' : 'none';
      st.webkitTransition = st.transition = drag === undefined ? '-webkit-transform 0.25s ease-out, transform 0.25s ease-out' : 'none';
      st.webkitTransform = st.transform = tr;
    }
    // Au repos, seul l'écran courant reste affiché : plus aucune superposition possible.
    if (drag === undefined) { hideTimer = setTimeout(function () { for (var j = 0; j < scrs.length; j++) { scrs[j].style.display = j === screenIdx ? 'block' : 'none'; } }, 320); }
    for (i = 0; i < dots.length; i++) { dots[i].className = i === screenIdx ? 'on' : ''; }
  }
  function layout() {
    if (!config) { return; }
    var grid = $('grid'), gap = 16, W = grid.clientWidth, H = grid.clientHeight, cols = config.grid.cols, rows = config.grid.rows;
    var cw = (W - gap * (cols - 1)) / cols, ch = (H - gap * (rows - 1)) / rows, scrs = grid.querySelectorAll('.scr'), j, i;
    for (j = 0; j < scrs.length; j++) {
      scrs[j].style.width = W + 'px'; scrs[j].style.height = H + 'px';
      var kids = scrs[j].children;
      for (i = 0; i < kids.length; i++) {
        var k = kids[i], x = +k.getAttribute('data-x'), y = +k.getAttribute('data-y'), w = +k.getAttribute('data-w'), h = +k.getAttribute('data-h');
        k.style.left = Math.round(x * (cw + gap)) + 'px'; k.style.top = Math.round(y * (ch + gap)) + 'px';
        k.style.width = Math.round(w * cw + (w - 1) * gap) + 'px'; k.style.height = Math.round(h * ch + (h - 1) * gap) + 'px';
      }
    }
    showScreen();
  }
  /* Balayage horizontal entre écrans (ignoré sur les curseurs). */
  (function () {
    var sx = 0, sy = 0, on = false, horiz = null, dx = 0;
    function inSlider(el) { while (el && el.nodeType === 1) { if (el.className && String(el.className).indexOf('slider') >= 0) { return true; } el = el.parentNode; } return false; }
    var g = $('grid');
    g.addEventListener('touchstart', function (ev) { var t = ev.touches[0]; sx = t.clientX; sy = t.clientY; dx = 0; horiz = null; on = screenCount > 1 && !inSlider(ev.target); }, false);
    g.addEventListener('touchmove', function (ev) {
      if (!on) { return; }
      var t = ev.touches[0], mx = t.clientX - sx, my = t.clientY - sy;
      if (horiz === null && (Math.abs(mx) > 10 || Math.abs(my) > 10)) { horiz = Math.abs(mx) > Math.abs(my); }
      if (horiz) {
        dx = mx;
        if ((screenIdx === 0 && dx > 0) || (screenIdx === screenCount - 1 && dx < 0)) { dx = dx / 3; }
        showScreen(dx);
      }
    }, false);
    function end() {
      if (!on) { return; } on = false;
      if (horiz) {
        if (dx < -60 && screenIdx < screenCount - 1) { screenIdx++; } else if (dx > 60 && screenIdx > 0) { screenIdx--; }
        showScreen();
      }
    }
    g.addEventListener('touchend', end, false); g.addEventListener('touchcancel', end, false);
  })();
  window.addEventListener('resize', layout, false);
  window.addEventListener('orientationchange', function () { setTimeout(layout, 300); }, false);

  function countKeys(pageId) { var p = config.pages[pageId]; return p ? p.cells.length : 0; }

  function buildCell(c, id) {
    var el = mk('div', 'cell');
    if (c.tone) { addCls(el, 'tone-' + c.tone); }
    var o = { el: el, cell: c };
    if (c.type === 'button') {
      buildButton(o, c, id);
    } else {
      buildWidget(o, c, id);
    }
    return o;
  }

  /* ---------- Anti-veille de la tablette : une mini-vidéo muette en boucle garde l'écran allumé (astuce NoSleep, seule possible sur Safari iOS). ---------- */
  var awake = { want: false, video: null };
  function setAwake(on) {
    awake.want = on;
    if (!awake.video) {
      var v = document.createElement('video');
      v.setAttribute('playsinline', ''); v.setAttribute('webkit-playsinline', ''); v.muted = true; v.loop = true;
      v.style.cssText = 'position:absolute;left:0;top:0;width:1px;height:1px;opacity:0.01;pointer-events:none';
      v.src = 'data:video/mp4;base64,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';
      document.body.appendChild(v); awake.video = v;
    }
    syncAwake();
  }
  function syncAwake() {
    var v = awake.video; if (!v) { return; }
    if (awake.want) { var p = v.play(); if (p && p.catch) { p.catch(function () {}); } } else { v.pause(); }
  }
  // Safari n'autorise la lecture qu'après un geste : on réessaie au prochain toucher.
  document.addEventListener('touchend', function () { if (awake.want && awake.video && awake.video.paused) { syncAwake(); } }, false);

  var ONOFF_SUB = { dark_mode_toggle: ['Désactivé', 'Activé'], keep_awake_toggle: ['Désactivé', 'Activé'] };
  function buildButton(o, c, id) {
    var el = o.el, ic = icon(c.icon, 'big'); el.appendChild(ic);
    var txt = mk('div', 'txt'); el.appendChild(txt);
    var ak = c.akind || '';
    function paint(on) {
      var label = c.label, sub = c.sublabel, ico = c.icon;
      if (ak === 'mic_mute_toggle') {
        if (on) { label = 'Micro coupé'; sub = 'Toucher pour réactiver'; ico = 'microphone-off'; } else { ico = 'microphone'; }
      } else if (ak === 'volume_mute_toggle') {
        if (on) { label = 'Son coupé'; sub = 'Toucher pour réactiver'; ico = 'volume-off'; }
      } else if (ONOFF_SUB[ak]) { sub = ONOFF_SUB[ak][on ? 1 : 0]; }
      txt.innerHTML = (c.tag ? '<div class="tag">' + esc(c.tag) + '</div>' : '') + '<div class="lab">' + esc(label) + '</div>' + (sub ? '<div class="sub">' + esc(sub) + '</div>' : '');
      setIcon(ic, ico); if (on) { addCls(el, 'on'); } else { rmCls(el, 'on'); }
    }
    paint(false);
    o.update = function (v) { var on = !!(v && v.on); paint(on); if (ak === 'keep_awake_toggle') { setAwake(on); } };
    if (ak === 'open_page') {
      el.appendChild(icon('chevron-right', 'chev'));
      onTap(el, function () { go(c.page); });
      return;
    }
    onTap(el, function () { addCls(el, 'flash'); setTimeout(function () { rmCls(el, 'flash'); }, 150); send({ t: 'press', id: id }); });
  }

  /* ----- Curseur ----- */
  function makeSlider(id, parent, onValue) {
    var s = mk('div', 'slider', '<div class="trk"></div><div class="fill"></div><div class="knob"></div>');
    var fill = s.children[1], knob = s.children[2], dragging = false, until = 0, lastSent = 0, md = false;
    function set(v) { v = clamp01(v); fill.style.width = (v * 100) + '%'; knob.style.left = (v * 100) + '%'; }
    function pos(ev) { var r = s.getBoundingClientRect(), t = ev.touches && ev.touches.length ? ev.touches[0] : (ev.changedTouches && ev.changedTouches.length ? ev.changedTouches[0] : ev); return clamp01((t.clientX - r.left) / (r.width || 1)); }
    function move(ev, final) {
      var v = pos(ev); set(v); onValue(v);
      var now = Date.now(); if (final || now - lastSent > 70) { lastSent = now; send({ t: 'slider', id: id, value: v }); }
    }
    s.addEventListener('touchstart', function (ev) { dragging = true; move(ev); ev.preventDefault(); }, false);
    s.addEventListener('touchmove', function (ev) { if (dragging) { move(ev); } ev.preventDefault(); }, false);
    s.addEventListener('touchend', function (ev) { if (dragging) { move(ev, true); } dragging = false; until = Date.now() + 700; ev.preventDefault(); }, false);
    s.addEventListener('mousedown', function (ev) { md = true; dragging = true; move(ev); }, false);
    document.addEventListener('mousemove', function (ev) { if (md) { move(ev); } }, false);
    document.addEventListener('mouseup', function (ev) { if (md) { md = false; move(ev, true); dragging = false; until = Date.now() + 700; } }, false);
    parent.appendChild(s);
    return { set: function (v) { if (!dragging && Date.now() > until) { set(v); return true; } return false; } };
  }

  /* ----- Widgets ----- */
  var WIDGETS = {};
  function buildWidget(o, c, id) {
    var el = o.el, w = c.widget, opt = c.options || {}, fn = WIDGETS[w];
    if (!fn) { el.appendChild(mk('div', 'txt', '<div class="lab">' + esc(w) + '</div><div class="sub">Widget inconnu</div>')); return; }
    addCls(el, 'w-' + w);
    fn(o, el, id, opt, c);
  }

  WIDGETS.clock = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Horloge</div><div class="big-num"></div><div class="sub"></div>';
    o.tick = function () {
      var d = new Date();
      el.children[1].textContent = pad2(d.getHours()) + ':' + pad2(d.getMinutes());
      el.children[2].textContent = DAYS[d.getDay()] + ' ' + d.getDate() + ' ' + MONTHS[d.getMonth()];
    };
    o.tick();
  };

  WIDGETS.world_clock = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Horloge mondiale</div><div class="rows"></div>';
    var rows = el.children[1];
    o.update = function (v) {
      var h = ''; for (var i = 0; v && i < v.length && i < 5; i++) { h += '<div class="row"><b>' + esc(v[i].time) + '</b><span>' + esc(v[i].name) + '</span></div>'; }
      rows.innerHTML = h;
    };
  };

  function sliderWidget(iconName, mutedIcon, label) {
    return function (o, el, id) {
      el.innerHTML = '<div class="sl-head"><span class="ic"></span><span class="nm">' + label + '</span><span class="val">–</span></div><div class="sl-foot"></div>';
      var head = el.children[0], ic = head.children[0], val = head.children[2], foot = el.children[1];
      setIcon(ic, iconName);
      var sl = makeSlider(id, el, function (v) { val.textContent = Math.round(v * 100) + ' %'; });
      o.update = function (v) {
        if (!v) { return; }
        if (sl.set(v.value)) { val.textContent = Math.round(v.value * 100) + ' %'; }
        if (v.muted) { addCls(el, 'muted-on'); setIcon(ic, mutedIcon); } else { rmCls(el, 'muted-on'); setIcon(ic, iconName); }
        foot.textContent = v.sub || '';
      };
    };
  }
  WIDGETS.volume = sliderWidget('volume-2', 'volume-off', 'Volume');
  WIDGETS.mic = sliderWidget('microphone', 'microphone-off', 'Micro');

  WIDGETS.now_playing = function (o, el, id) {
    el.innerHTML = '<div class="np-cover">Pochette</div><div class="np-info"><div class="np-eyebrow">LECTURE EN COURS</div><div class="np-title">Rien en lecture</div><div class="np-artist"></div></div><div class="bar np-bar"><i></i></div><div class="np-t1">0:00</div><div class="np-t2">0:00</div>';
    var cover = el.children[0], title = el.querySelector('.np-title'), artist = el.querySelector('.np-artist'), bar = el.querySelector('.bar > i'), t1 = el.querySelector('.np-t1'), t2 = el.querySelector('.np-t2');
    var m = { pos: 0, dur: 0, playing: false, at: Date.now(), art: -1 };
    function paintBar() {
      var p = m.pos + (m.playing ? (Date.now() - m.at) / 1000 : 0); if (m.dur > 0 && p > m.dur) { p = m.dur; }
      t1.textContent = fmtTime(p); t2.textContent = fmtTime(m.dur); bar.style.width = (m.dur > 0 ? (p / m.dur) * 100 : 0) + '%';
    }
    o.tick = paintBar;
    o.update = function (v) {
      if (!v) { return; }
      title.textContent = v.title || 'Rien en lecture';
      artist.textContent = v.title ? (v.artist || '') + (v.artist && v.app ? ' · ' : '') + (v.app || '') : '';
      m.pos = v.pos || 0; m.dur = v.dur || 0; m.playing = !!v.playing; m.at = Date.now();
      if (v.art !== m.art) {
        m.art = v.art; cover.innerHTML = '';
        if (v.art > 0) { var im = new Image(); im.onload = function () { cover.innerHTML = ''; cover.appendChild(im); }; im.src = '/art?v=' + v.art; } else { cover.textContent = 'Pochette'; }
      }
      paintBar();
    };
    onTap(el, function () { send({ t: 'press', id: id }); });
  };

  function timerModel(id, secs) {
    if (!local[id]) { local[id] = { running: false, left: secs, total: secs, end: 0, phase: 'work', done: false }; }
    return local[id];
  }
  function remaining(m) { return Math.max(0, Math.round((m.end - Date.now()) / 1000)); }

  WIDGETS.timer = function (o, el, id, opt) {
    var m = timerModel(id, (opt.minutes || 5) * 60);
    el.innerHTML = '<div class="eyebrow">Minuteur</div><div class="big-num"></div><div class="pill"></div>';
    var num = el.children[1], pill = el.children[2];
    function paint() {
      if (m.running) { m.left = remaining(m); if (m.left === 0) { m.running = false; m.done = true; toast('Minuteur terminé'); } }
      num.textContent = fmtTime(m.left);
      pill.textContent = m.running ? 'Pause' : (m.done ? 'Terminé · Relancer' : (m.left < m.total ? 'Reprendre' : 'Démarrer'));
      if (m.running) { addCls(el, 'run'); } else { rmCls(el, 'run'); }
    }
    o.tick = paint;
    onTap(el, function () {
      if (m.running) { m.running = false; m.left = remaining(m); }
      else { if (m.done || m.left <= 0) { m.left = m.total; m.done = false; } m.running = true; m.end = Date.now() + m.left * 1000; }
      paint();
    });
    paint();
  };

  WIDGETS.pomodoro = function (o, el, id, opt) {
    var work = (opt.work || 25) * 60, rest = (opt['break'] || 5) * 60, m = timerModel(id, work);
    el.innerHTML = '<div class="eyebrow">Pomodoro</div><div class="big-num"></div><div class="pill"></div>';
    var eb = el.children[0], num = el.children[1], pill = el.children[2];
    function paint() {
      if (m.running) {
        m.left = remaining(m);
        if (m.left === 0) {
          m.phase = m.phase === 'work' ? 'break' : 'work'; m.total = m.phase === 'work' ? work : rest; m.left = m.total; m.end = Date.now() + m.left * 1000;
          toast(m.phase === 'work' ? 'Au travail !' : 'Pause !');
        }
      }
      eb.textContent = m.phase === 'work' ? 'Pomodoro' : 'Pomodoro · pause';
      num.textContent = fmtTime(m.left);
      pill.textContent = m.running ? 'Pause' : (m.left < m.total ? 'Reprendre' : 'Démarrer');
      if (m.running) { addCls(el, 'run'); } else { rmCls(el, 'run'); }
    }
    o.tick = paint;
    onTap(el, function () {
      if (m.running) { m.running = false; m.left = remaining(m); } else { m.running = true; m.end = Date.now() + m.left * 1000; }
      paint();
    });
    var hold = null;
    el.addEventListener('touchstart', function () {
      hold = setTimeout(function () { m.running = false; m.phase = 'work'; m.total = work; m.left = work; paint(); toast('Pomodoro réinitialisé'); }, 900);
    }, false);
    el.addEventListener('touchend', function () { clearTimeout(hold); }, false);
    el.addEventListener('touchmove', function () { clearTimeout(hold); }, false);
    paint();
  };

  var WX = {
    0: ['Ciel dégagé', 'sun'], 1: ['Peu nuageux', 'sun'], 2: ['Éclaircies', 'cloud'], 3: ['Couvert', 'cloud'], 45: ['Brouillard', 'cloud'], 48: ['Brouillard givrant', 'cloud'],
    51: ['Bruine', 'cloud-rain'], 53: ['Bruine', 'cloud-rain'], 55: ['Bruine', 'cloud-rain'], 61: ['Pluie faible', 'cloud-rain'], 63: ['Pluie', 'cloud-rain'], 65: ['Forte pluie', 'cloud-rain'],
    71: ['Neige faible', 'snowflake'], 73: ['Neige', 'snowflake'], 75: ['Forte neige', 'snowflake'], 80: ['Averses', 'cloud-rain'], 81: ['Averses', 'cloud-rain'], 82: ['Fortes averses', 'cloud-rain'],
    95: ['Orage', 'bolt'], 96: ['Orage', 'bolt'], 99: ['Orage', 'bolt']
  };
  WIDGETS.weather = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Météo</div><span class="ic wx-ic"></span><div class="wx-main">–</div><div class="wx-sub">Chargement…</div>';
    var eb = el.children[0], ic = el.children[1], main = el.children[2], sub = el.children[3];
    o.update = function (v) {
      if (!v || v.temp === undefined || v.temp === null) { main.textContent = '–'; sub.textContent = v && v.error ? 'Météo indisponible' : 'Chargement…'; return; }
      var w = WX[v.code] || ['', 'cloud'];
      eb.textContent = 'Météo · ' + v.city; main.textContent = Math.round(v.temp) + '°'; setIcon(ic, w[1]);
      sub.textContent = w[0] + ' · vent ' + Math.round(v.wind) + ' km/h';
    };
  };

  function meterRow(label) { return '<div class="meter"><div class="m-l">' + label + '</div><div class="bar"><i></i></div></div>'; }
  WIDGETS.sysinfo = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Système</div><div class="rows" style="top:54px">' + meterRow('Processeur') + meterRow('Mémoire') + '<div class="row" style="font-size:19px"></div></div>';
    var bars = el.querySelectorAll('.bar > i'), labs = el.querySelectorAll('.m-l'), net = el.querySelector('.row');
    o.update = function (v) {
      if (!v) { return; }
      bars[0].style.width = v.cpu + '%'; bars[1].style.width = v.mem + '%';
      labs[0].textContent = 'Processeur · ' + Math.round(v.cpu) + ' %'; labs[1].textContent = 'Mémoire · ' + Math.round(v.mem) + ' %';
      net.innerHTML = '<span>Réseau ↓ ' + Math.round(v.down) + ' Ko/s · ↑ ' + Math.round(v.up) + ' Ko/s</span>';
    };
  };

  WIDGETS.vu_meter = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Niveau sonore</div><div class="vu"></div>';
    var vu = el.children[1], n = 14, bars = [], i;
    for (i = 0; i < n; i++) { var b = mk('i'); b.style.left = (i * 7.2) + '%'; vu.appendChild(b); bars.push(b); }
    o.update = function (v) {
      var lvl = v && v.level ? v.level : 0, lit = Math.round(Math.pow(lvl, 0.6) * n);
      for (var j = 0; j < n; j++) { bars[j].style.height = (18 + (j * 82 / n)) + '%'; bars[j].className = j < lit ? (j > n - 4 ? 'hot' : 'lit') : ''; }
    };
    o.update({ level: 0 });
  };

  WIDGETS.slideshow = function (o, el, id, opt) {
    var img = mk('div', 'slide-img'); el.appendChild(img);
    var count = 0, idx = -1, timer = null, secs = opt.seconds || 10;
    function next() {
      if (!count) { return; }
      idx = (idx + 1) % count;
      var u = '/slide?n=' + idx + '&w=' + Math.max(200, el.clientWidth) + '&h=' + Math.max(200, el.clientHeight), im = new Image();
      im.onload = function () { img.style.backgroundImage = 'url("' + u + '")'; };
      im.src = u;
    }
    o.update = function (v) {
      var c = v ? v.count : 0;
      if (c !== count) { count = c; idx = -1; next(); }
      if (!timer) { timer = setInterval(next, secs * 1000); }
      if (!count) { img.style.backgroundImage = 'none'; img.innerHTML = '<div style="padding:30px;color:var(--muted);font-size:20px">Aucune photo : choisissez un dossier dans l’éditeur.</div>'; } else { img.innerHTML = ''; }
    };
  };

  WIDGETS.battery = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Batteries</div><div class="rows"></div>';
    var rows = el.children[1];
    o.update = function (v) {
      var h = ''; for (var i = 0; v && i < v.length && i < 5; i++) { h += '<div class="row"><b>' + Math.round(v[i].level) + ' %</b><span>' + esc(v[i].name) + '</span></div>'; }
      rows.innerHTML = h || '<div class="row"><span>Aucun accessoire</span></div>';
    };
  };

  /* ----- Ressources système : une carte par mesure, avec historique ----- */
  function netCard(o, el) {
    var N = 24, hist = [], i, step = 100 / N, bars = [];
    el.innerHTML = '<div class="eyebrow">Réseau</div><div class="spark"></div><div class="nt"><div><em>Réception</em><b></b></div><div><em>Émission</em><b></b></div></div>';
    var sp = el.children[1], vals = el.querySelectorAll('.nt b');
    for (i = 0; i < N; i++) { var b = mk('i'); b.style.left = (i * step) + '%'; b.style.width = (step * 0.7) + '%'; sp.appendChild(b); bars.push(b); }
    o.update = function (v) {
      if (!v) { return; }
      hist.push(Math.min(100, Math.sqrt((v.down + v.up) / 10240) * 100)); if (hist.length > N) { hist.shift(); }
      for (var j = 0; j < N; j++) { var h = hist[j - (N - hist.length)]; bars[j].style.height = h === undefined ? '0' : Math.max(5, h) + '%'; }
      vals[0].textContent = ko(v.down); vals[1].textContent = ko(v.up);
    };
  }
  /* Jauge circulaire (SVG, Safari 9 compatible). */
  function gaugeCard(title, read) {
    var C = 2 * Math.PI * 46;
    return function (o, el) {
      el.innerHTML = '<div class="eyebrow">' + title + '</div><div class="gauge"><svg viewBox="0 0 100 100"><circle class="g-bg" cx="50" cy="50" r="46"></circle><circle class="g-fg" cx="50" cy="50" r="46" transform="rotate(-90 50 50)"></circle></svg><b>–</b></div><div class="sub"></div>';
      var fg = el.querySelector('.g-fg'), num = el.querySelector('.gauge b'), sub = el.children[2];
      fg.setAttribute('stroke-dasharray', '0 ' + C);
      o.update = function (v) {
        if (!v) { return; }
        var r = read(v), p = Math.max(0, Math.min(100, r.pct || 0));
        fg.setAttribute('stroke-dasharray', (C * p / 100) + ' ' + C);
        fg.setAttribute('class', p > 85 ? 'g-fg hot' : 'g-fg');
        num.textContent = Math.round(p) + ' %'; sub.textContent = r.sub;
      };
    };
  }
  function fmtGo(n) { return (Math.round(n * 10) / 10).toString().replace('.', ','); }
  function ko(n) { return n >= 1024 ? fmtGo(n / 1024) + ' Mo/s' : Math.round(n) + ' Ko/s'; }
  WIDGETS.cpu = gaugeCard('Processeur', function (v) { return { pct: v.cpu, sub: 'Charge globale' }; });
  WIDGETS.ram = gaugeCard('Mémoire', function (v) { return { pct: v.mem, sub: fmtGo(v.mem_used) + ' / ' + fmtGo(v.mem_total) + ' Go' }; });
  WIDGETS.disk = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Disques</div><div class="rows dk"></div>';
    var rows = el.children[1];
    o.update = function (v) {
      var d = v && v.disks, h = '', i;
      for (i = 0; d && i < d.length; i++) {
        h += '<div class="meter"><div class="m-l">' + esc(d[i].name) + ' · ' + Math.round(d[i].pct) + ' % · ' + fmtGo(d[i].free) + ' Go libres</div><div class="bar"><i style="width:' + Math.round(d[i].pct) + '%"></i></div></div>';
      }
      rows.innerHTML = h;
    };
  };
  WIDGETS.net = netCard;
  WIDGETS.uptime = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Allumé depuis</div><div class="big-num">–</div><div class="sub"></div>';
    var num = el.children[1], sub = el.children[2];
    o.update = function (v) {
      if (!v) { return; }
      var s = v.uptime || 0, d = Math.floor(s / 86400), h = Math.floor(s / 3600) % 24, m = Math.floor(s / 60) % 60;
      num.textContent = d > 0 ? d + ' j ' + h + ' h' : h + ' h ' + pad2(m);
      sub.textContent = d > 0 ? 'et ' + m + ' min' : 'depuis le démarrage';
    };
  };

  /* ----- Cartes ludiques et utilitaires locaux (sans le PC) ----- */
  function onHold(e, ms, fn) {
    var t = null;
    e.addEventListener('touchstart', function () { clearTimeout(t); t = setTimeout(function () { t = null; fn(); }, ms); }, false);
    e.addEventListener('touchend', function () { clearTimeout(t); }, false);
    e.addEventListener('touchmove', function () { clearTimeout(t); }, false);
  }
  function store(key, val) {
    try { if (val === undefined) { return window.localStorage.getItem(key); } window.localStorage.setItem(key, val); } catch (e) { return null; }
    return null;
  }

  WIDGETS.wanderer = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Petit bonhomme</div><div class="guy"><div class="shadow"></div><div class="guy-in"><div class="bob"><i class="lg l"></i><i class="lg r"></i><i class="ar l"></i><i class="ar r"></i><i class="bd"><i class="tuft"></i><i class="ey l"><i></i></i><i class="ey r"><i></i></i><i class="ck l"></i><i class="ck r"></i><i class="mo"></i></i></div></div></div>';
    var guy = el.children[1], inn = guy.children[1], x = -1, y = 0, wait = 0, faceLeft = false;
    function setPos(nx, ny, secs) {
      var tr = 'translate3d(' + Math.round(nx) + 'px,' + Math.round(ny) + 'px,0)';
      guy.style.webkitTransition = guy.style.transition = secs ? '-webkit-transform ' + secs + 's linear, transform ' + secs + 's linear' : 'none';
      guy.style.webkitTransform = guy.style.transform = tr;
    }
    o.tick = function () {
      var w = el.clientWidth - 2 - 44, h = el.clientHeight - 2 - 60 - 8;
      if (w <= 0 || h <= 0) { return; }
      if (x < 0) { x = Math.random() * w; y = 36 + Math.random() * (h - 36); setPos(x, y, 0); return; }
      if (Math.random() < 0.2) { addCls(guy, 'blink'); setTimeout(function () { rmCls(guy, 'blink'); }, 150); }
      if (wait > 0) { wait--; return; }
      if (Math.random() < 0.3) { wait = 1 + Math.floor(Math.random() * 2); return; }
      var nx = Math.random() * w, ny = 36 + Math.random() * Math.max(0, h - 36);
      var dist = Math.sqrt((nx - x) * (nx - x) + (ny - y) * (ny - y)), secs = Math.max(0.8, dist / 55);
      faceLeft = nx < x; inn.style.webkitTransform = inn.style.transform = faceLeft ? 'scaleX(-1)' : 'none';
      x = nx; y = ny; setPos(x, y, secs);
      addCls(guy, 'walk');
      wait = Math.round(secs);
      setTimeout(function () { rmCls(guy, 'walk'); }, secs * 1000);
    };
    onTap(el, function () { addCls(guy, 'hop'); setTimeout(function () { rmCls(guy, 'hop'); }, 450); });
    o.tick();
  };

  var PIPS = { 1: [4], 2: [2, 6], 3: [2, 4, 6], 4: [0, 2, 6, 8], 5: [0, 2, 4, 6, 8], 6: [0, 2, 3, 5, 6, 8] };
  WIDGETS.dice = function (o, el, id, opt) {
    var sides = Math.max(2, Math.min(100, Math.round(opt.sides || 6))), busy = false;
    el.innerHTML = '<div class="eyebrow">Dé · ' + sides + '</div><div class="die-wrap"><div class="die-sh"></div><div class="die"></div></div><div class="hint-line">Touchez pour lancer</div>';
    var wrap = el.children[1], die = wrap.children[1], hint = el.children[2];
    function show(n) {
      var h = '', i;
      if (sides === 6) { for (i = 0; i < 9; i++) { h += '<i></i>'; } die.innerHTML = h; for (i = 0; i < PIPS[n].length; i++) { die.children[PIPS[n][i]].className = 'on'; } rmCls(die, 'num'); }
      else { die.innerHTML = '<b>' + n + '</b>'; addCls(die, 'num'); }
    }
    function roll() {
      if (busy) { return; }
      busy = true; var k = 0, n = 1; addCls(wrap, 'roll'); hint.textContent = '';
      (function step() {
        n = 1 + Math.floor(Math.random() * sides); show(n); k++;
        if (k < 9) { setTimeout(step, 55 + k * 16); } else { rmCls(wrap, 'roll'); hint.textContent = sides === 6 ? 'Résultat : ' + n : ''; busy = false; }
      })();
    }
    onTap(el, roll);
    show(1 + Math.floor(Math.random() * sides));
  };

  WIDGETS.coin = function (o, el, id) {
    el.innerHTML = '<div class="eyebrow">Pile ou face</div><div class="coin-wrap"><div class="coin-sh"></div><div class="coin"><div class="coin-in"><span>?</span></div></div></div><div class="hint-line">Touchez pour lancer</div>';
    var wrap = el.children[1], coin = wrap.children[1], lab = coin.children[0].children[0], hint = el.children[2], busy = false, tally = { P: 0, F: 0 };
    onTap(el, function () {
      if (busy) { return; }
      busy = true; addCls(wrap, 'flip'); lab.textContent = ''; hint.textContent = '';
      setTimeout(function () {
        var pile = Math.random() < 0.5; rmCls(wrap, 'flip'); lab.textContent = pile ? 'PILE' : 'FACE';
        if (pile) { tally.P++; } else { tally.F++; }
        hint.textContent = 'Pile ' + tally.P + ' · Face ' + tally.F; busy = false;
      }, 800);
    });
  };

  WIDGETS.counter = function (o, el, id, opt) {
    var key = 'padrs.counter.' + id, n = parseInt(store(key), 10) || 0, held = false;
    el.innerHTML = '<div class="eyebrow">Compteur</div><div class="cnt-num"></div><div class="cnt-btns"><span class="m">−</span><span class="p">+</span></div>';
    var num = el.children[1];
    function paint(bump) {
      num.textContent = n; num.style.fontSize = (n > 999 ? 28 : (n > 99 ? 36 : 46)) + 'px';
      if (bump) { rmCls(num, 'bump'); void num.offsetWidth; addCls(num, 'bump'); }
    }
    onTap(el, function (ev) {
      if (held) { held = false; return; }
      var t = ev && (ev.changedTouches && ev.changedTouches[0] ? ev.changedTouches[0] : ev), r = el.getBoundingClientRect();
      var minus = t && t.clientX !== undefined && t.clientX < r.left + r.width / 2 && t.clientY > r.top + r.height * 0.6;
      n = minus ? Math.max(0, n - 1) : n + 1; store(key, String(n)); paint(true);
    });
    onHold(el, 900, function () { held = true; n = 0; store(key, '0'); paint(true); toast('Compteur remis à zéro'); });
    paint();
  };

  WIDGETS.stopwatch = function (o, el, id) {
    var m = local['sw' + id] || (local['sw' + id] = { running: false, acc: 0, start: 0 }), held = false;
    el.innerHTML = '<div class="eyebrow">Chronomètre</div><div class="big-num"></div><div class="pill"></div>';
    var num = el.children[1], pill = el.children[2];
    function total() { return m.acc + (m.running ? Date.now() - m.start : 0); }
    function paint() {
      var s = Math.floor(total() / 1000);
      num.textContent = s >= 3600 ? Math.floor(s / 3600) + ':' + pad2(Math.floor(s / 60) % 60) + ':' + pad2(s % 60) : fmtTime(s);
      pill.textContent = m.running ? 'Arrêter' : (m.acc ? 'Reprendre · maintenir = zéro' : 'Démarrer');
      if (m.running) { addCls(el, 'run'); } else { rmCls(el, 'run'); }
    }
    o.tick = paint;
    onTap(el, function () {
      if (held) { held = false; return; }
      if (m.running) { m.acc += Date.now() - m.start; m.running = false; } else { m.start = Date.now(); m.running = true; }
      paint();
    });
    onHold(el, 900, function () { held = true; m.running = false; m.acc = 0; paint(); toast('Chronomètre remis à zéro'); });
    paint();
  };

  WIDGETS.calendar = function (o, el) {
    el.innerHTML = '<div class="eyebrow"></div><div class="cal"></div>';
    var eb = el.children[0], cal = el.children[1], shown = '';
    o.tick = function () {
      var d = new Date(), key = d.getFullYear() + '-' + d.getMonth() + '-' + d.getDate();
      if (key === shown) { return; }
      shown = key; eb.textContent = MONTHS[d.getMonth()] + ' ' + d.getFullYear();
      var first = (new Date(d.getFullYear(), d.getMonth(), 1).getDay() + 6) % 7, days = new Date(d.getFullYear(), d.getMonth() + 1, 0).getDate();
      var h = '<table><tr><th>L</th><th>M</th><th>M</th><th>J</th><th>V</th><th>S</th><th>D</th></tr><tr>', i, col = 0;
      for (i = 0; i < first; i++) { h += '<td></td>'; col++; }
      for (i = 1; i <= days; i++) {
        if (col === 7) { h += '</tr><tr>'; col = 0; }
        h += '<td' + (i === d.getDate() ? ' class="today"' : '') + '><span>' + i + '</span></td>'; col++;
      }
      while (col < 7 && col > 0) { h += '<td></td>'; col++; }
      cal.innerHTML = h + '</tr></table>';
    };
    o.tick();
  };

  var BALL = ['Oui, sans aucun doute', 'C’est certain', 'Très probablement', 'Les signes disent oui', 'Demandez plus tard', 'Impossible à dire', 'Mieux vaut ne pas répondre', 'N’y comptez pas', 'Très peu probable', 'Ma réponse est non'];
  WIDGETS.magic8 = function (o, el) {
    el.innerHTML = '<div class="eyebrow">Boule magique</div><div class="ball"><span>8</span></div><div class="sub">Posez une question, touchez</div>';
    var ball = el.children[1], lab = ball.children[0], sub = el.children[2], busy = false;
    onTap(el, function () {
      if (busy) { return; }
      busy = true; addCls(ball, 'shake'); lab.textContent = '8'; lab.className = '';
      setTimeout(function () { rmCls(ball, 'shake'); lab.className = 'ans'; lab.textContent = ''; sub.textContent = BALL[Math.floor(Math.random() * BALL.length)]; lab.textContent = '✦'; busy = false; }, 800);
    });
  };

  WIDGETS.countdown = function (o, el, id, opt) {
    var label = opt.label || 'Compte à rebours', target = new Date(String(opt.date || '') + 'T00:00:00');
    el.innerHTML = '<div class="eyebrow">' + esc(label) + '</div><div class="big-num"></div><div class="sub"></div>';
    var num = el.children[1], sub = el.children[2];
    o.tick = function () {
      if (isNaN(target.getTime())) { num.textContent = '–'; sub.textContent = 'Choisissez une date dans l’éditeur'; return; }
      var days = Math.ceil((target.getTime() - Date.now()) / 86400000);
      if (days > 0) { num.textContent = days; sub.textContent = days === 1 ? 'jour restant' : 'jours restants'; }
      else if (days === 0) { num.textContent = '0'; sub.textContent = 'C’est aujourd’hui !'; }
      else { num.textContent = -days; sub.textContent = days === -1 ? 'jour écoulé' : 'jours écoulés'; }
    };
    o.tick();
  };

  WIDGETS.reflex = function (o, el, id) {
    var best = parseInt(store('padrs.reflex.' + id), 10) || 0, st = 'idle', t0 = 0, to = null;
    el.innerHTML = '<div class="eyebrow">Réflexes</div><div class="big-num">–</div><div class="pill"></div>';
    var num = el.children[1], pill = el.children[2];
    function idle(msg) { st = 'idle'; rmCls(el, 'run'); pill.textContent = msg || 'Touchez pour jouer'; }
    onTap(el, function () {
      if (st === 'idle') {
        st = 'wait'; num.textContent = '…'; pill.textContent = 'Attendez le vert';
        to = setTimeout(function () { st = 'go'; t0 = Date.now(); addCls(el, 'run'); num.textContent = 'GO'; pill.textContent = 'Touchez !'; }, 1200 + Math.random() * 2800);
      } else if (st === 'wait') {
        clearTimeout(to); num.textContent = 'Trop tôt'; idle();
      } else if (st === 'go') {
        var ms = Date.now() - t0; num.textContent = ms + ' ms';
        if (!best || ms < best) { best = ms; store('padrs.reflex.' + id, String(ms)); }
        idle('Record ' + best + ' ms · rejouer');
      }
    });
    idle(best ? 'Record ' + best + ' ms · jouer' : null);
  };

  function mergeState(values) {
    for (var id in values) {
      if (values.hasOwnProperty(id)) { state[id] = values[id]; if (cells[id] && cells[id].update) { cells[id].update(values[id]); } }
    }
  }

  /* ---------- Horloge locale et utilitaires ---------- */
  function tick() { for (var id in cells) { if (cells.hasOwnProperty(id) && cells[id].tick) { cells[id].tick(); } } }
  setInterval(tick, 1000);
  setInterval(function () {
    if (ws && ws.readyState === 1) {
      if (Date.now() - lastMsg > 20000) { try { ws.close(); } catch (e) { } } else { send({ t: 'get_state' }); }
    }
  }, 8000);

  var toastTimer = null;
  function toast(text, err) {
    var t = $('toast'); t.textContent = text; t.className = 'toast' + (err ? ' err' : '');
    clearTimeout(toastTimer); toastTimer = setTimeout(function () { addCls(t, 'hidden'); }, 2600);
  }

  document.addEventListener('visibilitychange', function () { if (!document.hidden) { connect(); } }, false);
  window.addEventListener('pageshow', connect, false);
  onTap($('back'), goBack);

  hydrateIcons(); buildKeypad(); drawDigits(); connect();
  setTimeout(function () { if (!authed && !ws) { $('boot-text').textContent = 'Padrs est injoignable. Vérifiez que le PC est allumé.'; } }, 6000);
})();
