// Éditeur de configuration Padrs. Servi uniquement sur 127.0.0.1 ; navigateur récent requis (pas la tablette).
'use strict';

const $ = (s, r = document) => r.querySelector(s);
const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

const ACTIONS = {
  media: { label: 'Touche multimédia', fields: [{ k: 'key', t: 'select', opts: [['play_pause', 'Lecture / pause'], ['next', 'Piste suivante'], ['prev', 'Piste précédente'], ['stop', 'Arrêt']], def: 'play_pause' }] },
  volume_step: { label: 'Volume + / −', fields: [{ k: 'delta', t: 'number', def: 5, label: 'Variation en % (négatif pour baisser)' }] },
  volume_mute_toggle: { label: 'Couper / rétablir le son' },
  mic_mute_toggle: { label: 'Couper / rétablir le micro' },
  open_page: { label: 'Ouvrir une page de la tablette', fields: [{ k: 'page', t: 'select', opts: () => openable().map((id) => [id, cfg.pages[id].name]), def: () => openable()[0] || '', label: 'Page' }] },
  open: { label: 'Ouvrir une appli, un fichier ou une URL', fields: [{ k: 'target', t: 'text', def: 'https://', label: 'Chemin ou adresse' }] },
  dark_mode_toggle: { label: 'Basculer le mode sombre' },
  keep_awake_toggle: { label: 'Empêcher la mise en veille' },
  lock: { label: 'Verrouiller la session' },
  screenshot: { label: 'Capture d’écran (dossier Images\\Padrs)' },
  keys: { label: 'Raccourci clavier', fields: [{ k: 'combo', t: 'text', def: 'ctrl+shift+m', label: 'Combinaison', hint: 'Exemples : ctrl+alt+t, win+d, ctrl+shift+m, f5' }] },
  text: { label: 'Saisie de texte', fields: [{ k: 'text', t: 'text', def: '', label: 'Texte à taper' }] },
  script: { label: 'Commande PowerShell', fields: [{ k: 'command', t: 'textarea', def: '', label: 'Commande', hint: 'Exécutée sans fenêtre, avec vos droits.' }] },
  shutdown: { label: 'Éteindre le PC' },
  restart: { label: 'Redémarrer le PC' },
  sleep: { label: 'Mettre en veille' },
  screen_off: { label: 'Éteindre l’écran' },
  audio_output_cycle: { label: 'Changer de sortie audio' },
  focus_settings: { label: 'Paramètres de notifications (mode Concentration)' },
};

// Présentation des actions dans le sélecteur : catégorie, icône, description courte.
const ACTION_CATS = [
  ['Son et média', ['media', 'volume_step', 'volume_mute_toggle', 'mic_mute_toggle', 'audio_output_cycle']],
  ['Tablette', ['open_page', 'dark_mode_toggle', 'keep_awake_toggle']],
  ['Lancer et saisir', ['open', 'keys', 'text', 'script', 'screenshot']],
  ['Système du PC', ['lock', 'screen_off', 'focus_settings', 'sleep', 'restart', 'shutdown']],
];
const ACTION_UI = {
  media: ['player-play', 'Multimédia', 'Lecture, pause, piste suivante…'], volume_step: ['volume-2', 'Volume +/−', 'Monte ou baisse le volume'],
  volume_mute_toggle: ['volume-off', 'Couper le son', 'Muet / rétabli'], mic_mute_toggle: ['microphone-off', 'Couper le micro', 'Muet / rétabli'],
  audio_output_cycle: ['headphones', 'Sortie audio', 'Passe à la suivante'], open_page: ['folder', 'Ouvrir une page', 'Navigation sur la tablette'],
  dark_mode_toggle: ['moon', 'Mode sombre', 'Bascule le thème Windows'], keep_awake_toggle: ['coffee', 'Rester éveillé', 'Empêche la veille'],
  open: ['external-link', 'Ouvrir…', 'Appli, fichier ou adresse'], keys: ['keyboard', 'Raccourci clavier', 'Ex. ctrl+shift+m'],
  text: ['pencil', 'Saisir du texte', 'Tape un texte'], script: ['terminal-2', 'Commande PowerShell', 'Exécutée en silence'],
  screenshot: ['screenshot', 'Capture d’écran', 'Dans Images\Padrs'], lock: ['lock', 'Verrouiller', 'Verrouille la session'],
  screen_off: ['device-desktop', 'Éteindre l’écran', 'Sans éteindre le PC'], focus_settings: ['bell-off', 'Concentration', 'Réglages de notifications'],
  sleep: ['zzz', 'Mise en veille', 'Met le PC en veille'], restart: ['refresh', 'Redémarrer', 'Redémarre le PC'], shutdown: ['power', 'Éteindre', 'Éteint le PC'],
};
let actPick = false;

const WIDGETS = {
  now_playing: { label: 'Lecture en cours', size: [2, 1] },
  clock: { label: 'Horloge', size: [1, 1] },
  world_clock: { label: 'Horloge mondiale', size: [1, 1] },
  timer: { label: 'Minuteur', size: [1, 1], fields: [{ k: 'minutes', t: 'number', def: 5, label: 'Durée en minutes' }] },
  pomodoro: { label: 'Pomodoro', size: [1, 1], fields: [{ k: 'work', t: 'number', def: 25, label: 'Travail (minutes)' }, { k: 'break', t: 'number', def: 5, label: 'Pause (minutes)' }] },
  weather: { label: 'Météo', size: [1, 1] },
  sysinfo: { label: 'Processeur, mémoire, réseau', size: [1, 1] },
  volume: { label: 'Curseur de volume', size: [2, 1] },
  mic: { label: 'Curseur du niveau micro', size: [2, 1] },
  vu_meter: { label: 'VU-mètre', size: [1, 1] },
  slideshow: { label: 'Diaporama photo', size: [2, 2], fields: [{ k: 'seconds', t: 'number', def: 10, label: 'Secondes par photo' }] },
  cpu: { label: 'Jauge processeur', size: [1, 1] },
  ram: { label: 'Jauge mémoire', size: [1, 1] },
  disk: { label: 'Jauge disque système', size: [1, 1] },
  net: { label: 'Débit réseau (large, historique)', size: [2, 1] },
  uptime: { label: 'Temps depuis le démarrage', size: [1, 1] },
  battery: { label: 'Batterie des accessoires Bluetooth', size: [1, 1] },
  wanderer: { label: 'Petit bonhomme qui se promène', size: [2, 2] },
  dice: { label: 'Dé', size: [1, 1], fields: [{ k: 'sides', t: 'number', def: 6, label: 'Nombre de faces' }] },
  coin: { label: 'Pile ou face', size: [1, 1] },
  counter: { label: 'Compteur (toucher = +1)', size: [1, 1] },
  stopwatch: { label: 'Chronomètre', size: [1, 1] },
  calendar: { label: 'Calendrier du mois', size: [2, 2] },
  magic8: { label: 'Boule magique', size: [1, 1] },
  countdown: { label: 'Compte à rebours (jours)', size: [1, 1], fields: [{ k: 'label', t: 'text', def: 'Vacances', label: 'Titre' }, { k: 'date', t: 'date', def: '', label: 'Date' }] },
  reflex: { label: 'Jeu de réflexes', size: [1, 1] },
};

const TONES = [['', 'Aucune'], ['teams', 'Teams'], ['zoom', 'Zoom'], ['slack', 'Slack'], ['meet', 'Meet'], ['danger', 'Danger (rouge)']];

let cfg, saved = '', icons = [], presets = [], images = [], info = {};
let page = 'home', scr = 0, sel = -1, iconTab = 'tabler', iconQuery = '';

const api = async (path, opts) => {
  const r = await fetch(path, opts);
  if (!r.ok && r.status !== 422) throw new Error(path + ' : ' + r.status);
  return r;
};

// ---------------------------------------------------------------- état

const isDirty = () => JSON.stringify(cfg) !== saved;
function refreshStatus(msg, cls) {
  const s = $('#status');
  if (msg) { s.textContent = msg; s.className = 'status ' + (cls || ''); }
  else if (isDirty()) { s.textContent = 'Modifications non enregistrées'; s.className = 'status dirty'; }
  else { s.textContent = 'Tout est enregistré'; s.className = 'status ok'; }
  $('#btn-save').disabled = !isDirty();
}
const touch = () => refreshStatus();
const cells = () => cfg.pages[page].cells;
const size = (c) => c.size || [1, 1];
// Pages qu'un bouton de la page courante peut ouvrir : ni elle-même, ni l'un de ses parents (le retour s'en charge).
const openable = () => { const bad = new Set([page]); for (let a = cfg.pages[page]?.parent; a && !bad.has(a); a = cfg.pages[a]?.parent) bad.add(a); return Object.keys(cfg.pages).filter((id) => !bad.has(id)); };
const openPage = (c) => (c.type === 'button' && c.action?.kind === 'open_page' ? c.action.page : null);
const onScr = (c) => (c.screen || 0) === scr;
const nScreensOf = (p) => Math.max(p.screens || 1, ...p.cells.map((c) => (c.screen || 0) + 1));
const nScreens = () => nScreensOf(cfg.pages[page]);
const orderedIds = () => [...(cfg.order || []).filter((id) => cfg.pages[id]), ...Object.keys(cfg.pages).filter((id) => !(cfg.order || []).includes(id))];
const setScr = (c, k) => { if (k) c.screen = k; else delete c.screen; };

// Convertit la page `id` en écrans supplémentaires de la page `target`.
function foldPage(id, target) {
  const P = cfg.pages[id], T = cfg.pages[target];
  if (!P || !T || id === target || id === 'home') return alert('Conversion impossible.');
  for (let a = target; a; a = cfg.pages[a]?.parent) if (a === id) return alert('Une page ne peut pas devenir un écran de l’un de ses propres sous-dossiers.');
  const base = nScreensOf(T), count = nScreensOf(P);
  if (!confirm(`Convertir « ${P.name} » en ${count > 1 ? count + ' écrans' : 'écran'} de « ${T.name} » ?
Les dossiers qui menaient à cette page seront supprimés.`)) return;
  P.cells.forEach((c) => setScr(c, (c.screen || 0) + base));
  T.cells.push(...P.cells);
  T.screens = base + count;
  Object.entries(cfg.pages).forEach(([k, q]) => { if (q.parent === id) q.parent = target; });
  Object.values(cfg.pages).forEach((q) => { q.cells = q.cells.filter((c) => !openPage(c) === id); });
  delete cfg.pages[id];
  cfg.order = orderedIds();
  page = target; scr = base; sel = -1; touch(); renderAll();
}
// Convertit l'écran affiché en une nouvelle page (dossier) de la page courante.
function unfoldScreen() {
  const P = cfg.pages[page], n = nScreens();
  if (n < 2) return alert('Une page garde au moins un écran.');
  const name = prompt('Nom de la nouvelle page ?', `${P.name} ${scr + 1}`);
  if (!name) return;
  const id = uniquePageId(name), moved = P.cells.filter(onScr), cur = scr, snap = structuredClone(cfg.pages);
  P.cells = P.cells.filter((c) => !onScr(c));
  moved.forEach((c) => delete c.screen);
  moved.filter((c) => cfg.pages[openPage(c)]).forEach((c) => { cfg.pages[openPage(c)].parent = id; });
  P.cells.forEach((c) => { if ((c.screen || 0) > cur) setScr(c, c.screen - 1); });
  P.screens = n - 1; if (P.screens <= 1) delete P.screens;
  cfg.pages[id] = { name, parent: page, cells: moved };
  // Dossier d'accès : première place libre, en commençant par l'écran voisin.
  let placed = false;
  for (let k = 0; k < n - 1 && !placed; k++) {
    scr = (Math.min(cur, n - 2) + k) % (n - 1);
    const pos = firstFree();
    if (pos) { cells().push(setScreen({ pos, type: 'button', icon: 'tabler:folder', label: name, sublabel: '', action: { kind: 'open_page', page: id } })); placed = true; }
  }
  if (!placed) {
    cfg.pages = snap; scr = cur;
    return alert('Aucune place libre sur les autres écrans pour le dossier d’accès : libérez une case, puis recommencez.');
  }
  sel = -1; touch(); renderAll();
}
function movePage(id, d) {
  const ord = orderedIds(), sib = ord.filter((k) => (cfg.pages[k].parent || null) === (cfg.pages[id].parent || null));
  const j = sib.indexOf(id) + d; if (j < 0 || j >= sib.length) return;
  const a = ord.indexOf(id), b = ord.indexOf(sib[j]);
  [ord[a], ord[b]] = [ord[b], ord[a]];
  cfg.order = ord; touch(); renderPages();
}
function moveScreen(d) {
  const j = scr + d; if (j < 0 || j >= nScreens()) return;
  cells().forEach((c) => { const s = c.screen || 0; if (s === scr) setScr(c, j); else if (s === j) setScr(c, scr); });
  scr = j; sel = -1; touch(); renderGrid(); renderInspector();
}
function setScreen(c) { if (scr) c.screen = scr; else delete c.screen; return c; }

function fits(x, y, w, h, ignore) {
  if (x < 0 || y < 0 || x + w > cfg.grid.cols || y + h > cfg.grid.rows) return false;
  return !cells().some((c, i) => {
    if (i === ignore || !onScr(c)) return false;
    const [cw, ch] = size(c);
    return x < c.pos[0] + cw && c.pos[0] < x + w && y < c.pos[1] + ch && c.pos[1] < y + h;
  });
}
function firstFree(w = 1, h = 1) {
  for (let y = 0; y < cfg.grid.rows; y++) for (let x = 0; x < cfg.grid.cols; x++) if (fits(x, y, w, h)) return [x, y];
  return null;
}
const slug = (s) => (s.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'page');
function uniquePageId(name) {
  let id = slug(name), n = 2;
  while (cfg.pages[id]) id = slug(name) + '-' + n++;
  return id;
}

// ---------------------------------------------------------------- icônes

function iconStyle(spec) {
  if (!spec) return '';
  const i = spec.indexOf(':');
  const kind = i < 0 ? 'tabler' : spec.slice(0, i), val = i < 0 ? spec : spec.slice(i + 1);
  if (kind === 'tabler') return `-webkit-mask-image:url(/client/icons/${encodeURIComponent(val)}.svg);mask-image:url(/client/icons/${encodeURIComponent(val)}.svg)`;
  if (kind === 'img') return `background:url(/api/none) center/contain no-repeat`;
  return '';
}
function iconHtml(spec, cls = '') {
  if (!spec) return '';
  const i = spec.indexOf(':');
  const kind = i < 0 ? 'tabler' : spec.slice(0, i), val = i < 0 ? spec : spec.slice(i + 1);
  if (kind === 'emoji') return `<span class="ic ${cls}" style="background:none;font-size:20px;line-height:22px;-webkit-mask:none;mask:none">${esc(val)}</span>`;
  if (kind === 'app') return `<span class="ic ${cls}" style="background:none;-webkit-mask:none;mask:none;font-size:11px">exe</span>`;
  if (kind === 'img') return `<span class="ic ${cls}" style="background:none;-webkit-mask:none;mask:none;font-size:11px">img</span>`;
  return `<span class="ic ${cls}" style="${iconStyle(spec)}"></span>`;
}

// ---------------------------------------------------------------- rendu

function renderAll() { renderPages(); renderSettings(); renderGrid(); renderInspector(); refreshStatus(); }

function renderPages() {
  const ids = orderedIds();
  const out = [];
  const walk = (parent, depth) => {
    ids.filter((id) => (cfg.pages[id].parent || null) === parent)
      .forEach((id) => {
        out.push(`<div class="page-item ${id === page ? 'on' : ''}" data-page="${esc(id)}" style="margin-left:${depth * 14}px">
          <span class="nm">${esc(cfg.pages[id].name)}</span><span class="n">${cfg.pages[id].cells.length}</span>
          <div class="acts"><button class="small" data-act="rename" data-page="${esc(id)}" title="Renommer">✎</button>
          ${id === 'home' ? '' : `<button class="small" data-act="page-up" data-page="${esc(id)}" title="Monter">▲</button><button class="small" data-act="page-down" data-page="${esc(id)}" title="Descendre">▼</button><button class="small" data-act="fold-page" data-page="${esc(id)}" title="Convertir en écran de la page parente">▦</button><button class="small danger" data-act="del-page" data-page="${esc(id)}" title="Supprimer">✕</button>`}</div></div>`);
        walk(id, depth + 1);
      });
  };
  walk(null, 0);
  // Pages orphelines (parent absent) : à afficher quand même.
  ids.filter((id) => cfg.pages[id].parent && !cfg.pages[cfg.pages[id].parent]).forEach((id) => out.push(`<div class="page-item" data-page="${esc(id)}">${esc(cfg.pages[id].name)} (orpheline)</div>`));
  $('#pages').innerHTML = out.join('');
}

// Applique le thème actif à l'aperçu de la grille (variables CSS de l'éditeur redéfinies localement).
function gridTheme() {
  const g = $('#grid'), t = cfg.theme || 'points';
  g.className = 'grid pv-' + (t === 'custom' ? 'points' : t);
  const map = { bg: '--bg', card: '--card', text: '--text', muted: '--muted', accent: '--accent' };
  for (const [k, v] of Object.entries(map)) {
    if (t === 'custom' && cfg.custom_theme?.[k]) g.style.setProperty(v, cfg.custom_theme[k]); else g.style.removeProperty(v);
  }
  if (t === 'custom') { g.style.setProperty('--line', 'rgba(128,128,128,.35)'); g.style.backgroundColor = cfg.custom_theme.bg; } else { g.style.removeProperty('--line'); g.style.backgroundColor = ''; }
}

function renderSettings() {
  $('#theme').value = cfg.theme;
  const cc = $('#custom-colors');
  cc.classList.toggle('hidden', cfg.theme !== 'custom');
  if (cfg.theme === 'custom') {
    const names = { bg: 'Fond', card: 'Cases', text: 'Texte', muted: 'Texte discret', accent: 'Accent' };
    cc.innerHTML = Object.entries(names).map(([k, l]) => `<label>${l}<input type="color" data-color="${k}" value="${esc(cfg.custom_theme[k] || '#000000')}"></label>`).join('');
  }
  $('#cols').value = cfg.grid.cols; $('#rows').value = cfg.grid.rows;
  $('#w-city').value = cfg.settings.weather.city; $('#w-lat').value = cfg.settings.weather.lat; $('#w-lon').value = cfg.settings.weather.lon;
  $('#slides-dir').value = cfg.settings.slideshow_dir || '';
  $('#port').textContent = cfg.settings.port;
}

function renderGrid() {
  $('#page-title').textContent = cfg.pages[page].name;
  const n = nScreens(); if (scr >= n) scr = n - 1;
  $('#screens').innerHTML = Array.from({ length: n }, (_, k) => `<button class="scr-tab ${k === scr ? 'on' : ''}" data-scr="${k}">Écran ${k + 1}</button>`).join('')
    + '<button class="scr-tab" data-act="add-screen" title="Ajouter un écran (à balayer sur la tablette)">＋ Écran</button>'
    + (n > 1 ? '<button class="scr-tab" data-act="scr-left" title="Déplacer cet écran vers la gauche">◀</button><button class="scr-tab" data-act="scr-right" title="Déplacer cet écran vers la droite">▶</button>' : '')
    + (n > 1 ? '<button class="scr-tab" data-act="unfold-screen" title="Transformer cet écran en page (dossier)">Convertir en page</button>' : '')
    + (n > 1 ? '<button class="scr-tab" data-act="del-screen" title="Supprimer cet écran et ses cases">Supprimer cet écran</button>' : '');
  const g = $('#grid');
  gridTheme();
  g.style.gridTemplateColumns = `repeat(${cfg.grid.cols}, 1fr)`;
  g.style.gridTemplateRows = `repeat(${cfg.grid.rows}, minmax(110px, auto))`;
  const occ = new Set();
  const parts = [];
  cells().forEach((c, i) => {
    if (!onScr(c)) return;
    const [w, h] = size(c);
    for (let dx = 0; dx < w; dx++) for (let dy = 0; dy < h; dy++) occ.add(`${c.pos[0] + dx},${c.pos[1] + dy}`);
    const bad = !fits(c.pos[0], c.pos[1], w, h, i);
    const label = c.type === 'widget' ? (WIDGETS[c.widget]?.label || c.widget) : c.label;
    const sub = openPage(c) ? '→ ' + (cfg.pages[openPage(c)]?.name || '?') : c.type === 'button' ? (c.sublabel || '') : '';
    parts.push(`<div class="gcell ${i === sel ? 'sel' : ''} ${bad ? 'bad' : ''} ${c.tone === 'danger' ? 'danger' : ''}" draggable="true" data-i="${i}"
      style="grid-column:${c.pos[0] + 1} / span ${w};grid-row:${c.pos[1] + 1} / span ${h}">
      ${iconHtml(c.icon)}<span class="kind">${c.type === 'button' ? 'Bouton' : 'Widget'}</span>
      ${c.tag ? `<div class="tg">${esc(c.tag)}</div>` : ''}<div class="lb">${esc(label)}</div><div class="sb">${esc(sub)}</div></div>`);
  });
  for (let y = 0; y < cfg.grid.rows; y++) for (let x = 0; x < cfg.grid.cols; x++) {
    if (!occ.has(`${x},${y}`)) parts.push(`<button class="slot" data-x="${x}" data-y="${y}" style="grid-column:${x + 1};grid-row:${y + 1}" title="Ajouter une case">＋</button>`);
  }
  g.innerHTML = parts.join('');
}

function fieldHtml(f, value, attr) {
  const v = value ?? (typeof f.def === 'function' ? f.def() : f.def) ?? '';
  const label = f.label ? `<span>${esc(f.label)}</span>` : '';
  const hint = f.hint ? `<div class="hint">${esc(f.hint)}</div>` : '';
  if (f.t === 'select') return `<label>${label}<select ${attr}>${(typeof f.opts === 'function' ? f.opts() : f.opts).map(([val, lab]) => `<option value="${esc(val)}" ${val === v ? 'selected' : ''}>${esc(lab)}</option>`).join('')}</select></label>`;
  if (f.t === 'textarea') return `<label>${label}<textarea ${attr}>${esc(v)}</textarea></label>${hint}`;
  return `<label>${label}<input type="${f.t}" ${attr} value="${esc(v)}"></label>${hint}`;
}

function renderInspector() {
  const el = $('#inspector');
  const c = cells()[sel];
  if (!c) { el.innerHTML = '<h3>Case</h3><p class="hint">Sélectionnez une case de la grille pour la modifier.</p>'; return; }
  const [w, h] = size(c);
  let html = `<h3>${c.type === 'button' ? 'Bouton' : 'Widget'}</h3>`;
  html += `<div class="row2"><label>Colonne<input type="number" min="1" data-f="x" value="${c.pos[0] + 1}"></label><label>Ligne<input type="number" min="1" data-f="y" value="${c.pos[1] + 1}"></label></div>
    <div class="row2"><label>Largeur<input type="number" min="1" data-f="w" value="${w}"></label><label>Hauteur<input type="number" min="1" data-f="h" value="${h}"></label></div>`;
  if (c.type !== 'widget') {
    html += `<label>Titre<input type="text" data-f="label" value="${esc(c.label)}"></label>
      <label>Sous-titre<input type="text" data-f="sublabel" value="${esc(c.sublabel)}"></label>
      <div class="row2"><label>Étiquette<input type="text" data-f="tag" value="${esc(c.tag)}" placeholder="ex. TEAMS"></label>
      <label>Couleur<select data-f="tone">${TONES.map(([v, l]) => `<option value="${v}" ${v === (c.tone || '') ? 'selected' : ''}>${l}</option>`).join('')}</select></label></div>`;
    html += iconSection(c);
  }
  if (c.type === 'button') {
    const kind = c.action?.kind || 'keys';
    const cur = ACTION_UI[kind] || ['tool', ACTIONS[kind].label, ''];
    html += `<h3>Action</h3><div class="act-cur">${iconHtml('tabler:' + cur[0])}<div class="tx"><b>${esc(cur[1])}</b><span>${esc(ACTIONS[kind].label)}</span></div>
      <button class="small" data-act="act-toggle">${actPick ? 'Fermer' : 'Changer'}</button></div>`;
    if (actPick) {
      html += '<div class="act-pick">' + ACTION_CATS.map(([cat, ks]) => `<div class="act-cat">${esc(cat)}</div><div class="act-grid">${ks.map((k) => {
        const u = ACTION_UI[k];
        return `<button class="act-tile ${k === kind ? 'on' : ''} ${['shutdown', 'restart', 'sleep'].includes(k) ? 'warn' : ''}" data-akind-pick="${k}" title="${esc(ACTIONS[k].label)}">${iconHtml('tabler:' + u[0])}<b>${esc(u[1])}</b><span>${esc(u[2])}</span></button>`;
      }).join('')}</div>`).join('') + '</div>';
    }
    (ACTIONS[kind].fields || []).forEach((f) => { html += fieldHtml(f, c.action?.[f.k], `data-a="${f.k}" data-num="${f.t === 'number' ? 1 : 0}"`); });
    if (kind === 'open_page') html += `<button class="small" data-act="goto-folder">Aller à cette page</button> <button class="small" data-act="fold-folder">Convertir en écran de cette page</button>`;
    if (['shutdown', 'restart'].includes(kind)) html += '<p class="hint">⚠ Aucune confirmation n’est demandée sur la tablette.</p>';
  } else {
    const wd = WIDGETS[c.widget] || {};
    html += `<h3>Widget</h3><label>Type<select data-f="widget">${Object.entries(WIDGETS).map(([k, x]) => `<option value="${k}" ${k === c.widget ? 'selected' : ''}>${esc(x.label)}</option>`).join('')}</select></label>`;
    (wd.fields || []).forEach((f) => { html += fieldHtml(f, c.options?.[f.k], `data-o="${f.k}" data-num="${f.t === 'number' ? 1 : 0}"`); });
    if (c.widget === 'world_clock') {
      const zones = (c.options?.zones || [{ name: 'Paris', tz: 'Europe/Paris' }, { name: 'New York', tz: 'America/New_York' }, { name: 'Tokyo', tz: 'Asia/Tokyo' }]).map((z) => `${z.name}|${z.tz}`).join('\n');
      html += `<label>Villes (une par ligne : Nom|Fuseau)<textarea data-zones>${esc(zones)}</textarea></label><div class="hint">Fuseaux au format IANA, ex. Europe/Paris, America/Chicago.</div>`;
    }
    if (c.widget === 'slideshow') html += '<div class="hint">Le dossier des photos se règle dans « Réglages du PC ».</div>';
    if (c.widget === 'weather') html += '<div class="hint">La ville se règle dans « Réglages du PC ».</div>';
  }
  html += '<h3>Case</h3><button class="small danger" data-act="del-cell">Supprimer cette case</button>';
  el.innerHTML = html;
}

function iconSection(c) {
  const i = (c.icon || '').indexOf(':');
  const cur = c.icon ? `<div class="cur-icon">${iconHtml(c.icon)}<code>${esc(c.icon)}</code><button class="small" data-act="icon-clear">Aucune</button></div>` : '<div class="hint">Aucune icône</div>';
  const tab = (k, l) => `<button class="small ${iconTab === k ? 'on' : ''}" data-icontab="${k}">${l}</button>`;
  let body = '';
  if (iconTab === 'tabler') {
    const q = iconQuery.trim().toLowerCase();
    const list = icons.filter((n) => !q || n.includes(q)).slice(0, 140);
    body = `<input type="text" data-iconq placeholder="Rechercher (ex. micro, video, lock)…" value="${esc(iconQuery)}">
      <div class="icons">${list.map((n) => `<button title="${esc(n)}" data-icon="tabler:${esc(n)}" class="${c.icon === 'tabler:' + n || c.icon === n ? 'on' : ''}">${iconHtml('tabler:' + n)}</button>`).join('')}</div>`;
  } else if (iconTab === 'emoji') {
    body = `<label>Emoji<input type="text" data-emoji maxlength="8" value="${c.icon?.startsWith('emoji:') ? esc(c.icon.slice(6)) : ''}" placeholder="🎧"></label>`;
  } else if (iconTab === 'img') {
    body = `<div class="icons" style="grid-template-columns:repeat(4,1fr)">${images.map((n) => `<button data-icon="img:${esc(n)}" class="${c.icon === 'img:' + n ? 'on' : ''}" title="${esc(n)}"><img src="/api/none" alt="" style="display:none">${esc(n.length > 10 ? n.slice(0, 9) + '…' : n)}</button>`).join('')}</div>
      <label>Envoyer une image (PNG ou JPG, réduite à 512 px)<input type="file" accept="image/png,image/jpeg" data-upload></label>`;
  } else {
    body = `<label>Chemin d’un programme (.exe)<input type="text" data-app value="${c.icon?.startsWith('app:') ? esc(c.icon.slice(4)) : ''}" placeholder="C:\\Program Files\\App\\app.exe"></label>
      <div class="hint">L’icône du programme est extraite et envoyée à la tablette.</div>`;
  }
  return `<h3>Icône</h3>${cur}<div class="tabs">${tab('tabler', 'Tabler')}${tab('emoji', 'Emoji')}${tab('img', 'Image')}${tab('app', 'Programme')}</div><div class="picker">${body}</div>`;
}

// ---------------------------------------------------------------- créations et modifications

function select(i) { actPick = false; sel = i; renderGrid(); renderInspector(); }

function addCell(c) {
  cells().push(setScreen(c));
  select(cells().length - 1);
  touch(); renderPages();
}

const WIDGET_CATS = [
  ['Temps', ['clock', 'world_clock', 'timer', 'pomodoro', 'stopwatch', 'countdown', 'calendar']],
  ['Son', ['now_playing', 'volume', 'mic', 'vu_meter']],
  ['Système', ['sysinfo', 'cpu', 'ram', 'disk', 'net', 'uptime', 'battery']],
  ['Infos et photos', ['weather', 'slideshow']],
  ['Jeux et détente', ['dice', 'coin', 'counter', 'magic8', 'reflex', 'wanderer']],
];
const WIDGET_ICON = {
  clock: 'clock', world_clock: 'world', timer: 'hourglass', pomodoro: 'alarm', stopwatch: 'clock-hour-4', countdown: 'flag', calendar: 'calendar',
  now_playing: 'music', volume: 'volume-2', mic: 'microphone', vu_meter: 'activity', sysinfo: 'chart-line', cpu: 'cpu', ram: 'database',
  disk: 'server', net: 'network', uptime: 'power', battery: 'battery', weather: 'cloud-rain', slideshow: 'photo',
  dice: 'layout-grid', coin: 'star', counter: 'plus', magic8: 'wand', reflex: 'bolt', wanderer: 'ghost',
};

function newCellModal(x, y) {
  const tile = (data, ic, title, sub, cls = '') => `<button class="new-tile ${cls}" data-new="${data}">${iconHtml('tabler:' + ic)}<b>${esc(title)}</b><span>${esc(sub)}</span></button>`;
  $('#modal-box').innerHTML = `<h2>Nouvelle case</h2>
    <div class="act-cat">Bouton</div>
    <div class="new-grid">
      ${tile('button', 'bolt', 'Bouton d’action', 'Lance une action sur le PC')}
      ${tile('folder', 'folder', 'Vers une nouvelle page', 'Crée la page et le bouton')}
      ${tile('presets', 'rocket', 'Raccourcis prêts', 'Teams, Zoom, Meet, Slack…')}
    </div>
    ${WIDGET_CATS.map(([cat, ks]) => `<div class="act-cat">Widget · ${esc(cat)}</div><div class="new-grid">${ks.map((k) => tile('widget:' + k, WIDGET_ICON[k] || 'apps', WIDGETS[k].label, WIDGETS[k].size.join('×'))).join('')}</div>`).join('')}
    <p><button class="btn" data-act="close-modal">Annuler</button></p>`;
  $('#modal').classList.remove('hidden');
  $('#modal-box').onclick = (e) => {
    const t = e.target.closest('[data-new],[data-act]');
    if (!t) return;
    if (t.dataset.act === 'close-modal') return closeModal();
    const kind = t.dataset.new;
    if (kind === 'presets') return presetsModal();
    closeModal();
    if (kind === 'button') {
      addCell({ pos: [x, y], type: 'button', icon: 'tabler:bolt', label: 'Nouveau bouton', sublabel: '', action: { kind: 'keys', combo: 'ctrl+shift+m' } });
      actPick = true; renderInspector();
    } else if (kind === 'folder') {
      const name = prompt('Nom de la nouvelle page ?', 'Nouvelle page');
      if (!name) return;
      const id = uniquePageId(name);
      cfg.pages[id] = { name, parent: page, cells: [] };
      addCell({ pos: [x, y], type: 'button', icon: 'tabler:folder', label: name, sublabel: '', action: { kind: 'open_page', page: id } });
    } else {
      const w = kind.split(':')[1], [sw, sh] = WIDGETS[w].size;
      const [fw, fh] = fits(x, y, sw, sh) ? [sw, sh] : [1, 1];
      const cell = { pos: [x, y], type: 'widget', widget: w };
      if (fw * fh !== 1) cell.size = [fw, fh];
      addCell(cell);
    }
  };
}
function closeModal() { $('#modal').classList.add('hidden'); }

function presetsModal() {
  const groups = {};
  presets.forEach((p) => (groups[p.app] ||= []).push(p));
  $('#modal-box').innerHTML = `<h2>Préréglages de raccourcis</h2><p class="hint">Les combinaisons sont celles par défaut de chaque application ; modifiez-les ensuite si besoin.</p>
    ${Object.entries(groups).map(([app, list]) => `<div class="preset-group">${esc(app)} <button class="small" data-all="${esc(app)}">Tout ajouter</button></div>
      ${list.map((p) => `<div class="preset" data-preset="${esc(p.app)}|${esc(p.label)}">${iconHtml('tabler:' + p.icon)}${esc(p.label)}<span class="k">${esc(p.cell.sublabel)}</span></div>`).join('')}`).join('')}
    <p><button class="btn" data-act="close-modal">Fermer</button></p>`;
  $('#modal').classList.remove('hidden');
  $('#modal-box').onclick = (e) => {
    const t = e.target.closest('[data-preset],[data-all],[data-act]');
    if (!t) return;
    if (t.dataset.act === 'close-modal') return closeModal();
    const add = (p) => {
      const pos = firstFree();
      if (!pos) { alert('La page est pleine : agrandissez la grille ou supprimez une case.'); return false; }
      cells().push(setScreen({ ...structuredClone(p.cell), pos }));
      return true;
    };
    if (t.dataset.all) { for (const p of groups[t.dataset.all]) if (!add(p)) break; }
    else { const [app, label] = t.dataset.preset.split('|'); add(presets.find((p) => p.app === app && p.label === label)); }
    select(cells().length - 1); touch(); renderPages();
  };
}

// ---------------------------------------------------------------- événements

document.addEventListener('click', async (e) => {
  const t = e.target.closest('button, .page-item, .gcell, .slot');
  if (!t) return;
  const act = t.dataset.act;
  if (t.dataset.akindPick !== undefined) {
    const c = cells()[sel], v = t.dataset.akindPick;
    if (c && ACTIONS[v]) {
      if (c.action?.kind !== v) {
        const a = { kind: v };
        (ACTIONS[v].fields || []).forEach((fl) => (a[fl.k] = typeof fl.def === 'function' ? fl.def() : fl.def));
        c.action = a; touch(); renderGrid(); renderPages();
      }
      actPick = false; renderInspector();
    }
    return;
  }
  if (act === 'act-toggle') { actPick = !actPick; renderInspector(); return; }
  if (act === 'rename') {
    e.stopPropagation();
    const id = t.dataset.page, name = prompt('Nouveau nom de la page ?', cfg.pages[id].name);
    if (name) { cfg.pages[id].name = name; touch(); renderAll(); }
  } else if (act === 'del-page') {
    e.stopPropagation();
    const id = t.dataset.page;
    if (!confirm(`Supprimer la page « ${cfg.pages[id].name} » et ses sous-pages ?`)) return;
    const doomed = new Set([id]);
    for (let grew = true; grew;) { grew = false; for (const [k, p] of Object.entries(cfg.pages)) if (p.parent && doomed.has(p.parent) && !doomed.has(k)) { doomed.add(k); grew = true; } }
    doomed.forEach((k) => delete cfg.pages[k]);
    Object.values(cfg.pages).forEach((p) => (p.cells = p.cells.filter((c) => !doomed.has(openPage(c)))));
    if (doomed.has(page)) page = 'home', scr = 0;
    sel = -1; touch(); renderAll();
  } else if (t.dataset.scr !== undefined) {
    scr = +t.dataset.scr; sel = -1; renderGrid(); renderInspector();
  } else if (act === 'page-up' || act === 'page-down') {
    e.stopPropagation(); movePage(t.dataset.page, act === 'page-up' ? -1 : 1);
  } else if (act === 'fold-page') {
    e.stopPropagation(); const id = t.dataset.page; foldPage(id, cfg.pages[id].parent && cfg.pages[cfg.pages[id].parent] ? cfg.pages[id].parent : 'home');
  } else if (act === 'fold-folder') {
    foldPage(openPage(cells()[sel]), page);
  } else if (act === 'unfold-screen') {
    unfoldScreen();
  } else if (act === 'scr-left' || act === 'scr-right') {
    moveScreen(act === 'scr-left' ? -1 : 1);
  } else if (act === 'add-screen') {
    const p = cfg.pages[page]; p.screens = nScreens() + 1; scr = p.screens - 1; sel = -1; touch(); renderGrid(); renderInspector();
  } else if (act === 'del-screen') {
    const n = cells().filter(onScr).length;
    if (n && !confirm(`Supprimer cet écran et ses ${n} case(s) ?`)) return;
    const p = cfg.pages[page], total = nScreens();
    p.cells = p.cells.filter((c) => !onScr(c));
    p.cells.forEach((c) => { if ((c.screen || 0) > scr) { c.screen--; if (!c.screen) delete c.screen; } });
    p.screens = total - 1; if (p.screens <= 1) delete p.screens;
    sel = -1; touch(); renderGrid(); renderInspector(); renderPages();
  } else if (t.classList.contains('page-item')) {
    page = t.dataset.page; scr = 0; sel = -1; renderAll();
  } else if (t.classList.contains('slot')) {
    newCellModal(+t.dataset.x, +t.dataset.y);
  } else if (t.classList.contains('gcell')) {
    select(+t.dataset.i);
  } else if (act === 'del-cell') {
    cells().splice(sel, 1); sel = -1; touch(); renderAll();
  } else if (act === 'goto-folder') {
    page = openPage(cells()[sel]); scr = 0; sel = -1; renderAll();
  } else if (act === 'icon-clear') {
    cells()[sel].icon = ''; touch(); renderGrid(); renderInspector();
  } else if (t.dataset.icontab) {
    iconTab = t.dataset.icontab; renderInspector();
  } else if (t.dataset.icon) {
    cells()[sel].icon = t.dataset.icon; touch(); renderGrid(); renderInspector();
  }
});

$('#btn-add-page').onclick = () => {
  const name = prompt('Nom de la nouvelle page ?', 'Nouvelle page');
  if (!name) return;
  const id = uniquePageId(name);
  cfg.pages[id] = { name, parent: page, cells: [] };
  page = id; scr = 0; sel = -1; touch(); renderAll();
};
$('#btn-presets').onclick = presetsModal;
$('#modal').addEventListener('click', (e) => { if (e.target.id === 'modal') closeModal(); });
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') closeModal();
  if (e.key === 'Delete' && sel >= 0 && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) { cells().splice(sel, 1); sel = -1; touch(); renderAll(); }
});

// Glisser-déposer d'une case vers une case libre.
let dragIdx = -1;
document.addEventListener('dragstart', (e) => { const g = e.target.closest?.('.gcell'); if (g) { dragIdx = +g.dataset.i; e.dataTransfer.effectAllowed = 'move'; e.dataTransfer.setData('text/plain', String(dragIdx)); } });
document.addEventListener('dragover', (e) => { const s = e.target.closest?.('.slot'); if (s && dragIdx >= 0) { e.preventDefault(); s.classList.add('over'); } });
document.addEventListener('dragleave', (e) => e.target.closest?.('.slot')?.classList.remove('over'));
document.addEventListener('drop', (e) => {
  const s = e.target.closest?.('.slot');
  if (!s || dragIdx < 0) return;
  e.preventDefault();
  const c = cells()[dragIdx], [w, h] = size(c), x = +s.dataset.x, y = +s.dataset.y;
  if (fits(x, y, w, h, dragIdx)) { c.pos = [x, y]; sel = dragIdx; touch(); renderGrid(); renderInspector(); }
  dragIdx = -1;
});
document.addEventListener('dragend', () => { dragIdx = -1; });

// Champs de l'inspecteur et des réglages.
document.addEventListener('input', async (e) => {
  const t = e.target;
  const c = cells()?.[sel];
  if (t.dataset.f && c) {
    const f = t.dataset.f, v = t.value;
    if (['x', 'y', 'w', 'h'].includes(f)) {
      const n = Math.max(1, parseInt(v, 10) || 1);
      if (f === 'x') c.pos[0] = n - 1; else if (f === 'y') c.pos[1] = n - 1;
      else { const [w, h] = size(c); c.size = f === 'w' ? [n, h] : [w, n]; if (c.size[0] === 1 && c.size[1] === 1) delete c.size; }
    } else if (f === 'akind') {
      const a = { kind: v };
      (ACTIONS[v].fields || []).forEach((fl) => (a[fl.k] = typeof fl.def === 'function' ? fl.def() : fl.def));
      c.action = a; renderInspector();
    } else if (f === 'widget') {
      c.widget = v; c.options = undefined; delete c.options; renderInspector();
    } else if (f === 'page') c.page = v;
    else if (f === 'label' || f === 'sublabel' || f === 'tag' || f === 'tone') c[f] = v;
    touch(); renderGrid(); if (c.type !== 'widget') renderPages();
  } else if (t.dataset.a && c) {
    c.action[t.dataset.a] = t.dataset.num === '1' ? Number(t.value) || 0 : t.value; touch(); renderGrid();
  } else if (t.dataset.o && c) {
    (c.options ||= {})[t.dataset.o] = t.dataset.num === '1' ? (Number(t.value) || 0) : t.value; touch();
  } else if (t.dataset.zones !== undefined && c) {
    const zones = t.value.split('\n').map((l) => l.trim()).filter(Boolean).map((l) => { const [name, tz] = l.split('|'); return { name: (name || '').trim(), tz: (tz || '').trim() }; }).filter((z) => z.name && z.tz);
    (c.options ||= {}).zones = zones; touch();
  } else if (t.dataset.iconq !== undefined) {
    iconQuery = t.value; const pos = t.selectionStart; renderInspector(); const n = $('[data-iconq]'); n.focus(); n.setSelectionRange(pos, pos);
  } else if (t.dataset.emoji !== undefined && c) {
    c.icon = t.value ? 'emoji:' + t.value : ''; touch(); renderGrid();
  } else if (t.dataset.app !== undefined && c) {
    c.icon = t.value ? 'app:' + t.value : ''; touch(); renderGrid();
  } else if (t.dataset.color) {
    cfg.custom_theme[t.dataset.color] = t.value; touch(); gridTheme();
  } else if (t.id === 'theme') { cfg.theme = t.value; touch(); renderSettings(); gridTheme(); }
  else if (t.id === 'cols' || t.id === 'rows') {
    const n = Math.min(12, Math.max(1, parseInt(t.value, 10) || 1));
    cfg.grid[t.id] = n; touch(); renderGrid();
  } else if (t.id === 'w-city') { cfg.settings.weather.city = t.value; touch(); }
  else if (t.id === 'w-lat') { cfg.settings.weather.lat = Number(t.value) || 0; touch(); }
  else if (t.id === 'w-lon') { cfg.settings.weather.lon = Number(t.value) || 0; touch(); }
  else if (t.id === 'slides-dir') { cfg.settings.slideshow_dir = t.value; touch(); }
});

document.addEventListener('change', async (e) => {
  const t = e.target;
  if (t.dataset.upload !== undefined && t.files[0]) {
    const f = t.files[0];
    const r = await api('/api/images/upload?name=' + encodeURIComponent(f.name.replace(/[^\w.\-]+/g, '_')), { method: 'POST', body: f });
    if (!r.ok) { alert('Image refusée : ' + (await r.text())); return; }
    const { name } = await r.json();
    images = await (await api('/api/images')).json();
    cells()[sel].icon = 'img:' + name; touch(); renderGrid(); renderInspector();
  }
});

// ---------------------------------------------------------------- enregistrement

async function save() {
  const r = await api('/api/config', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(cfg) });
  const box = $('#errors');
  if (r.ok) {
    saved = JSON.stringify(cfg); box.classList.add('hidden'); refreshStatus('Enregistré — les tablettes sont à jour', 'ok'); setTimeout(refreshStatus, 2500);
  } else {
    const { errors } = await r.json();
    box.innerHTML = '<b>Enregistrement refusé :</b><ul>' + errors.map((x) => `<li>${esc(x)}</li>`).join('') + '</ul>';
    box.classList.remove('hidden');
  }
}
$('#btn-save').onclick = save;
$('#btn-revert').onclick = async () => {
  if (isDirty() && !confirm('Abandonner les changements non enregistrés ?')) return;
  await load(); $('#errors').classList.add('hidden');
};
document.addEventListener('keydown', (e) => { if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); if (isDirty()) save(); } });
window.addEventListener('beforeunload', (e) => { if (isDirty()) { e.preventDefault(); e.returnValue = ''; } });

async function load() {
  [cfg, icons, presets, images, info] = await Promise.all(['/api/config', '/api/icons', '/api/presets', '/api/images', '/api/info'].map(async (p) => (await api(p)).json()));
  saved = JSON.stringify(cfg);
  if (!cfg.pages[page]) page = 'home';
  sel = -1;
  const conn = $('#conn');
  conn.innerHTML = info.url ? `Sur la tablette, ouvrez Safari à l’adresse <b>padrs.local:${info.port}</b> ou <b>${esc(info.url.replace('http://', ''))}</b>, puis ajoutez la page à l’écran d’accueil.<br>Appareils appairés : ${info.devices.length ? info.devices.map((d) => esc(d.name)).join(', ') : 'aucun'}.` : 'Réseau local introuvable.';
  renderAll();
}

load().catch((e) => { document.body.innerHTML = `<p style="padding:30px">Impossible de joindre Padrs : ${esc(e.message)}. Lancez padrs.exe.</p>`; });
