// Test de bout en bout du serveur Padrs, sans toucher au PC.
// Usage : node tests/e2e.mjs <code d'appairage affiché par « padrs --headless »> [hôte:port]
// Lancer le serveur avec PADRS_DIR=<dossier temporaire> pour ne pas toucher aux vrais réglages.
const code = process.argv[2];
const host = process.argv[3] || '127.0.0.1:7341';
if (!code) { console.error('code manquant'); process.exit(2); }

let failed = 0;
function check(name, ok, extra) {
  console.log((ok ? 'OK   ' : 'ECHEC') + ' ' + name + (ok || extra === undefined ? '' : ' → ' + JSON.stringify(extra)));
  if (!ok) failed++;
}

function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket('ws://' + host + '/ws');
    const inbox = [];
    const waiters = [];
    ws.onmessage = (ev) => {
      const m = JSON.parse(ev.data);
      const i = waiters.findIndex((w) => w.pred(m));
      if (i >= 0) waiters.splice(i, 1)[0].resolve(m); else inbox.push(m);
    };
    ws.onerror = (e) => reject(new Error('connexion impossible'));
    ws.onopen = () => resolve({
      send: (o) => ws.send(JSON.stringify(o)),
      close: () => ws.close(),
      next: (pred = () => true, ms = 2500) => new Promise((res) => {
        const i = inbox.findIndex(pred);
        if (i >= 0) return res(inbox.splice(i, 1)[0]);
        const w = { pred, resolve: res };
        waiters.push(w);
        setTimeout(() => { const j = waiters.indexOf(w); if (j >= 0) { waiters.splice(j, 1); res(null); } }, ms);
      }),
    });
  });
}

// 1. Une connexion neuve demande l'authentification.
let c = await open();
let m = await c.next();
check('la connexion demande l\'authentification', m && m.t === 'need_auth', m);

// 2. Sans jeton, un appui n'a aucun effet (ni état, ni toast).
c.send({ t: 'press', id: 'home:7' });
c.send({ t: 'view', page: 'home' });
m = await c.next((x) => x.t === 'state' || x.t === 'toast' || x.t === 'config', 700);
check('appareil non appairé : aucune réponse à un appui', m === null, m);

// 3. Mauvais jeton refusé.
c.send({ t: 'auth', token: 'faux' });
m = await c.next((x) => x.t === 'denied');
check('jeton inconnu refusé', m && m.reason === 'token', m);

// 4. Mauvais code refusé, bon code accepté.
const wrong = code === '000000' ? '111111' : '000000';
c.send({ t: 'pair', code: wrong, name: 'Test' });
m = await c.next((x) => x.t === 'denied');
check('mauvais code refusé', m && m.reason === 'code', m);
c.send({ t: 'pair', code, name: 'Test e2e' });
m = await c.next((x) => x.t === 'paired' || x.t === 'denied');
check('bon code accepté, jeton de 64 caractères hexadécimaux', m && m.t === 'paired' && /^[0-9a-f]{64}$/.test(m.token), m);
const token = m && m.token;
c.close();

// 5. Reconnexion avec le jeton : configuration filtrée.
c = await open();
await c.next();
c.send({ t: 'auth', token });
m = await c.next((x) => x.t === 'auth_ok');
check('authentification par jeton', m !== null);
const cfg = (await c.next((x) => x.t === 'config'))?.config;
check('la configuration est envoyée', !!cfg && !!cfg.pages?.home);
check('les réglages du PC ne sont pas envoyés', cfg && cfg.settings === undefined);
const cells = Object.values(cfg.pages).flatMap((p) => p.cells);
check('aucune action (commande) n\'est envoyée', cells.every((x) => x.action === undefined), cells.find((x) => x.action));
check('chaque bouton n\'expose que le type de son action', cells.filter((x) => x.type === 'button').every((x) => typeof x.akind === 'string'));

// 6. L'état des widgets arrive pour la page affichée seulement.
c.send({ t: 'view', page: 'home' });
const st = await c.next((x) => x.t === 'state', 4000);
check('état des widgets reçu', st !== null && Object.keys(st.values).length > 0, st);
if (st) {
  const keys = Object.keys(st.values);
  check('état : uniquement la page affichée', keys.every((k) => k.startsWith('home:')), keys);
  const vol = st.values['home:5'];
  check('widget volume : valeur entre 0 et 1', vol && vol.value >= 0 && vol.value <= 1 && typeof vol.muted === 'boolean', vol);
  const clock = st.values['home:3'];
  check('widget local (horloge) : rien à pousser', clock === undefined);
}
c.send({ t: 'view', page: 'visio' });
const st2 = await c.next((x) => x.t === 'state', 1200);
check('page Visio : aucun widget, aucun état', st2 === null, st2);
c.close();

// 7. Le code est à usage unique.
c = await open();
await c.next();
c.send({ t: 'pair', code, name: 'Rejeu' });
m = await c.next((x) => x.t === 'denied' || x.t === 'paired');
check('le code ne sert qu\'une fois', m && m.t === 'denied', m);

// 8. Limitation : au plus 5 essais par minute, puis blocage.
let blocked = false;
for (let i = 0; i < 8 && !blocked; i++) {
  c.send({ t: 'pair', code: '999999', name: 'Force brute' });
  const r = await c.next((x) => x.t === 'denied');
  if (r && r.reason === 'blocked') blocked = true;
}
check('blocage après des essais répétés', blocked);
c.close();

console.log(failed ? `\n${failed} échec(s)` : '\ntout est bon');
process.exit(failed ? 1 : 0);
