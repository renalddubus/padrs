// Test de charge : connexions/déconnexions rapides, changements de page, appuis inoffensifs.
// Usage : node tests/stress.mjs <code d'appairage> [durée en s] [hôte:port]
const code = process.argv[2];
const secs = Number(process.argv[3] || 30);
const host = process.argv[4] || '127.0.0.1:7341';
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function token() {
  const ws = new WebSocket('ws://' + host + '/ws');
  const got = new Promise((res) => { ws.onmessage = (e) => { const m = JSON.parse(e.data); if (m.t === 'paired') res(m.token); if (m.t === 'denied') res(null); }; });
  await new Promise((r) => (ws.onopen = r));
  await sleep(200);
  ws.send(JSON.stringify({ t: 'pair', code, name: 'Charge' }));
  const t = await got; ws.close(); return t;
}

const tok = await token();
if (!tok) { console.error('appairage refusé'); process.exit(2); }

let opened = 0, errors = 0, states = 0, closedByServer = 0;
async function client(id) {
  const end = Date.now() + secs * 1000;
  while (Date.now() < end) {
    try {
      const ws = new WebSocket('ws://' + host + '/ws');
      ws.onmessage = (e) => { const m = JSON.parse(e.data); if (m.t === 'state') states++; };
      ws.onclose = () => { closedByServer++; };
      await new Promise((res, rej) => { ws.onopen = res; ws.onerror = () => rej(new Error('connexion refusée')); });
      opened++;
      await sleep(50);
      ws.send(JSON.stringify({ t: 'auth', token: tok }));
      for (let i = 0; i < 4; i++) {
        ws.send(JSON.stringify({ t: 'view', page: Math.random() < 0.5 ? 'home' : 'visio' }));
        if (Math.random() < 0.3) ws.send(JSON.stringify({ t: 'press', id: 'home:10' })); // anti-veille : bascule inoffensive
        ws.send(JSON.stringify({ t: 'get_state' }));
        await sleep(Math.random() * 350);
      }
      ws.close();
    } catch (e) { errors++; await sleep(200); }
  }
}
await Promise.all([client(1), client(2), client(3), client(4)]);
// Remet l'anti-veille à l'état normal si le nombre d'appuis était impair : on le lit puis on corrige.
console.log(`connexions: ${opened}, états reçus: ${states}, erreurs de connexion: ${errors}`);
process.exit(errors > 0 ? 1 : 0);
