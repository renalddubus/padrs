// Test des actions Windows réelles, depuis une tablette simulée. Chaque essai remet l'état d'origine.
// Usage : node tests/actions.mjs <code d'appairage> [hôte:port]   (serveur lancé avec PADRS_DIR isolé)
// Ne touche ni aux touches multimédia, ni au verrouillage, ni à l'alimentation.
import { existsSync, unlinkSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const code = process.argv[2];
const host = process.argv[3] || '127.0.0.1:7341';
const editor = 'http://127.0.0.1:' + (Number(host.split(':')[1]) + 1);
let failed = 0;
const check = (n, ok, extra) => { console.log((ok ? 'OK   ' : 'ECHEC') + ' ' + n + (ok || extra === undefined ? '' : ' → ' + JSON.stringify(extra))); if (!ok) failed++; };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

const ws = new WebSocket('ws://' + host + '/ws');
const inbox = [];
let waiters = [];
ws.onmessage = (ev) => { const m = JSON.parse(ev.data); const i = waiters.findIndex((w) => w.pred(m)); if (i >= 0) waiters.splice(i, 1)[0].res(m); else inbox.push(m); };
await new Promise((r) => (ws.onopen = r));
const send = (o) => ws.send(JSON.stringify(o));
const next = (pred, ms = 3000) => new Promise((res) => {
  const i = inbox.findIndex(pred); if (i >= 0) return res(inbox.splice(i, 1)[0]);
  const w = { pred, res }; waiters.push(w);
  setTimeout(() => { const j = waiters.indexOf(w); if (j >= 0) { waiters.splice(j, 1); res(null); } }, ms);
});
// Dernière valeur connue d'une case.
const last = {};
ws.addEventListener('message', (ev) => { const m = JSON.parse(ev.data); if (m.t === 'state') Object.assign(last, m.values); });
async function value(id, pred, ms = 3000) {
  const t0 = Date.now();
  while (Date.now() - t0 < ms) { if (last[id] !== undefined && (!pred || pred(last[id]))) return last[id]; await sleep(100); }
  return undefined;
}

await next((m) => m.t === 'need_auth');
send({ t: 'pair', code, name: 'Test actions' });
const paired = await next((m) => m.t === 'paired');
send({ t: 'auth', token: paired.token });
await next((m) => m.t === 'auth_ok');
const cfgMsg = await next((m) => m.t === 'config');
send({ t: 'view', page: 'home' });
check('appairé et connecté', !!paired && !!cfgMsg);

// Micro : couper puis rétablir.
const mic0 = (await value('home:4')).on;
send({ t: 'press', id: 'home:4' });
let v = await value('home:4', (x) => x.on !== mic0);
check('micro : le bouton bascule le mutisme', v && v.on === !mic0, v);
send({ t: 'press', id: 'home:4' });
v = await value('home:4', (x) => x.on === mic0);
check('micro : état d\'origine rétabli', v && v.on === mic0, v);

// Anti-veille.
const ka0 = (await value('home:10')).on;
send({ t: 'press', id: 'home:10' });
v = await value('home:10', (x) => x.on !== ka0);
check('anti-veille : activé', v && v.on === !ka0, v);
send({ t: 'press', id: 'home:10' });
v = await value('home:10', (x) => x.on === ka0);
check('anti-veille : désactivé', v && v.on === ka0, v);

// Curseur de volume.
const vol0 = (await value('home:5')).value;
send({ t: 'slider', id: 'home:5', value: 0.3 });
v = await value('home:5', (x) => Math.abs(x.value - 0.3) < 0.03);
check('volume : le curseur règle le volume à 30 %', !!v, last['home:5']);
send({ t: 'slider', id: 'home:5', value: vol0 });
v = await value('home:5', (x) => Math.abs(x.value - vol0) < 0.03);
check('volume : volume d\'origine rétabli', !!v, last['home:5']);
send({ t: 'slider', id: 'home:5', value: 7 }); // valeur hors plage : doit être bornée à 100 %
await sleep(400);
send({ t: 'slider', id: 'home:5', value: vol0 });
v = await value('home:5', (x) => Math.abs(x.value - vol0) < 0.03);
check('volume : valeur hors plage sans effet dangereux', !!v);

// Thème sombre : on bascule, on vérifie, on remet.
const dm0 = (await value('home:9')).on;
send({ t: 'press', id: 'home:9' });
v = await value('home:9', (x) => x.on !== dm0, 4000);
check('thème sombre : bascule', v && v.on === !dm0, v);
send({ t: 'press', id: 'home:9' });
v = await value('home:9', (x) => x.on === dm0, 4000);
check('thème sombre : état d\'origine rétabli', v && v.on === dm0, v);

// Capture d'écran.
inbox.length = 0; // on oublie les messages des essais précédents
send({ t: 'press', id: 'home:8' });
const toast = await next((m) => m.t === 'toast' && /Capture/.test(m.text), 6000);
check('capture : message de confirmation', toast && !toast.error && /capture-\d+\.png/.test(toast.text), toast);
if (toast) {
  const f = toast.text.match(/capture-\d+\.png/)[0];
  const dir = join(process.env.USERPROFILE, 'Pictures', 'Padrs');
  check('capture : fichier créé', existsSync(join(dir, f)));
  try { unlinkSync(join(dir, f)); } catch {}
}

// Raccourci clavier : Ctrl+Alt+T n'a pas de effet sous Windows ; on vérifie seulement l'absence d'erreur.
inbox.length = 0;
send({ t: 'press', id: 'home:11' });
const err = await next((m) => m.t === 'toast', 800);
check('raccourci clavier : pas d\'erreur', err === null, err);

// Une case inexistante ou un dossier ne fait rien.
inbox.length = 0;
send({ t: 'press', id: 'home:999' });
send({ t: 'press', id: 'zzz:0' });
send({ t: 'press', id: 'home:6' });
const none = await next((m) => m.t === 'toast', 600);
check('case inconnue ou dossier : sans effet', none === null, none);

// L'éditeur : lecture, refus d'une configuration invalide, mise à jour poussée à la tablette.
let r = await fetch(editor + '/api/config', { headers: { Host: '127.0.0.1:' + editor.split(':')[2] } });
const cfg = await r.json();
check('éditeur : lecture de la configuration', r.ok && cfg.pages?.home);
const bad = structuredClone(cfg); bad.pages.home.cells[0].pos = [9, 9];
r = await fetch(editor + '/api/config', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(bad) });
check('éditeur : configuration invalide refusée (422)', r.status === 422, r.status);
const light = structuredClone(cfg); light.theme = 'papier';
r = await fetch(editor + '/api/config', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(light) });
const pushed = await next((m) => m.t === 'config' && m.config.theme === 'papier');
check('éditeur : le changement de thème arrive sur la tablette', r.ok && pushed !== null);
r = await fetch(editor + '/api/config', { method: 'PUT', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(cfg) });
check('éditeur : configuration d\'origine rétablie', r.ok);
// Hôte étranger : refusé (protection contre le rebond DNS).
const evil = await fetch(editor + '/api/config', { headers: { Origin: 'http://evil.example' } });
check('éditeur : origine étrangère refusée', evil.status === 403, evil.status);

ws.close();
console.log(failed ? `\n${failed} échec(s)` : '\ntout est bon');
process.exit(failed ? 1 : 0);
