// Gages rooms (Lagon "Gages" tab): a few friends in the same Valorant game share one room.
// The host spins two wheels (a condition, a gage), the rule is the same for everyone, anyone can
// add +1 to anyone, and each Lagon sends its own automatic counts from its last match.
//
// One Durable Object per room code, WebSockets with hibernation (an idle room costs nothing).
// Lagon connects to  wss://<relay>/gages/<CODE>?id=<random id>&name=<pseudo>[&create=1]
// and receives the whole room state as JSON after every change: {t:"state", room:{...}}.
// Messages from Lagon: {t:"spin"} {t:"keep"} {t:"drop", rid} {t:"plus", pid, rid, d:1|-1}
// {t:"case", w:"c"|"g", text} {t:"start"} {t:"end"} {t:"again"} {t:"auto", matchId, counts:{rid:n}}
// {t:"lists"} (reset the wheels to the default lists).
// Nothing about the players is kept after the room is empty for 12 hours.

const MAX_PLAYERS = 10;
const MAX_RULES = 4;
const MAX_CASES = 24;
const IDLE_MS = 12 * 3600 * 1000;
const CODE_RE = /^[A-HJ-NP-Z2-9]{6}$/; // no I, O, 0, 1
const ID_RE = /^[0-9a-z]{12}$/; // what Lagon makes; never a JS property name like __proto__

// auto conditions: counted by each Lagon from its last Valorant match (see app.js, gagesAuto)
export const COND = [
  { t: 'Se plaindre du timing' },
  { t: 'Mourir en premier dans une manche', auto: 'firstDeath' },
  { t: 'Rater un one-tap' },
  { t: 'Finir avec plus de morts que de kills', auto: 'negative' },
  { t: 'Dire « gg » avant la fin' },
  { t: 'Faire moins de 10 kills', auto: 'under10' },
  { t: 'Rager sur un coéquipier' },
  { t: 'Perdre la game', auto: 'lost' },
];
export const GAGE = [
  { t: '5 pompes', n: 5, u: 'pompes' },
  { t: '10 squats', n: 10, u: 'squats' },
  { t: '20 abdos', n: 20, u: 'abdos' },
  { t: 'Gainage 30 s', n: 30, u: 's de gainage' },
  { t: '10 jumping jacks', n: 10, u: 'jumping jacks' },
  { t: 'Parler avec un accent 1 manche' },
  { t: '1 manche au Sheriff' },
  { t: 'Crosshair rose 1 manche' },
];

const clean = (s, max) =>
  String(s ?? '')
    .replace(/[\u0000-\u001f\u007f<>]/g, '')
    .replace(/\s+/g, ' ')
    .trim()
    .slice(0, max);

// "12 pompes" → {n: 12, u: "pompes"}: a custom gage with a number adds up in the recap
function parseGage(t) {
  const m = /^(\d{1,3})\s*(.+)$/.exec(t);
  return m && +m[1] > 0 ? { t, n: +m[1], u: m[2] } : { t };
}

function pickIndex(n) {
  const a = new Uint32Array(1);
  crypto.getRandomValues(a);
  return a[0] % n;
}

const rid = () => Math.random().toString(36).slice(2, 8);

export class Room {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.env = env;
    this.s = null; // room state, loaded from storage on first use (memory is lost when hibernating)
    this.lastMsg = new Map(); // socket → time of its last message (anti-spam, memory only)
    // a "ping" text is answered without waking the room up
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair('ping', 'pong'));
  }

  async load() {
    if (!this.s) this.s = (await this.ctx.storage.get('s')) || null;
    return this.s;
  }

  async save() {
    const now = Date.now();
    const alarmDue = now - (this.s.alarmAt || 0) > 3600e3; // the 12 h alarm moved at most once an hour
    this.s.touched = now;
    if (alarmDue) this.s.alarmAt = now;
    await this.ctx.storage.put('s', this.s);
    if (alarmDue) await this.ctx.storage.setAlarm(now + IDLE_MS);
  }

  async alarm() {
    const s = await this.load();
    if (s && Date.now() - (s.touched || 0) >= IDLE_MS - 60000 && this.ctx.getWebSockets().length === 0) {
      await this.ctx.storage.deleteAll();
      this.s = null;
    } else if (s) {
      await this.ctx.storage.setAlarm(Date.now() + IDLE_MS);
    }
  }

  async fetch(req) {
    if (req.headers.get('Upgrade') !== 'websocket') return new Response('websocket only', { status: 426 });
    const url = new URL(req.url);
    const code = url.pathname.split('/')[2];
    const id = url.searchParams.get('id') || '';
    const name = clean(url.searchParams.get('name'), 24) || 'Joueur';
    const create = url.searchParams.get('create') === '1';
    if (!ID_RE.test(id)) return new Response('id', { status: 400 });

    let s = await this.load();
    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);
    this.ctx.acceptWebSocket(server, [id]);

    const refuse = (why) => {
      server.send(JSON.stringify({ t: 'error', why }));
      server.close(4000, why);
      return new Response(null, { status: 101, webSocket: client });
    };
    if (create) {
      if (s && s.players.length) return refuse('taken');
      s = this.s = {
        code, host: id, owner: id, phase: 'lobby', players: [], rules: [], counts: {}, auto: {},
        conds: COND.slice(), gages: GAGE.slice(), spin: null, since: 0, created: Date.now(),
      };
    } else if (!s || !s.players.length) {
      return refuse('notfound');
    }
    let p = s.players.find((x) => x.id === id);
    if (!p) {
      if (s.players.length >= MAX_PLAYERS) return refuse('full');
      p = { id, name };
      s.players.push(p);
    } else {
      p.name = name;
    }
    p.on = true;
    // the creator gets the host role back when they come back (a Wi-Fi drop moves it for a while);
    // "online" from the live sockets, never from the stored p.on (stale after hibernation)
    if (id === s.owner || this.ctx.getWebSockets(s.host).length === 0) s.host = id;
    await this.save();
    this.broadcast();
    return new Response(null, { status: 101, webSocket: client });
  }

  broadcast(gone = null) {
    const s = this.s;
    if (!s) return;
    const open = this.ctx.getWebSockets().filter((ws) => ws !== gone);
    const online = new Set(open.flatMap((ws) => this.ctx.getTags(ws)));
    for (const p of s.players) p.on = online.has(p.id);
    const msg = JSON.stringify({ t: 'state', room: s });
    for (const ws of open) {
      try {
        ws.send(msg);
      } catch {}
    }
  }

  async webSocketMessage(ws, raw) {
    if (typeof raw !== 'string' || raw.length > 2000) return;
    const now = Date.now();
    if (now - (this.lastMsg.get(ws) || 0) < 60) return; // 1 message every 60 ms at most per Lagon
    this.lastMsg.set(ws, now);
    let m;
    try {
      m = JSON.parse(raw);
    } catch {
      return;
    }
    if (!m || typeof m !== 'object') return;
    const s = await this.load();
    if (!s) return;
    const [id] = this.ctx.getTags(ws);
    if (!s.players.some((p) => p.id === id)) return;
    const host = id === s.host;
    const before = JSON.stringify(s);
    const count = (pid, r) => {
      if (!Object.hasOwn(s.counts, pid)) s.counts[pid] = {};
      if (!Object.hasOwn(s.counts[pid], r)) s.counts[pid][r] = 0;
    };

    switch (m.t) {
      case 'spin': // the host spins; everyone animates to the same result (seq changes)
        if (!host || s.rules.length >= MAX_RULES) return;
        s.seq = (s.seq || 0) + 1;
        // a condition already in a rule is not picked again (unless every case is used)
        const used = new Set(s.rules.map((r) => r.c.t));
        const free = s.conds.map((c, i) => i).filter((i) => !used.has(s.conds[i].t));
        const c = free.length ? free[pickIndex(free.length)] : pickIndex(s.conds.length);
        s.spin = { seq: s.seq, c, g: pickIndex(s.gages.length) };
        break;
      case 'keep': {
        if (!host || !s.spin || s.spin.kept || s.rules.length >= MAX_RULES) return;
        const c = s.conds[s.spin.c], g = s.gages[s.spin.g];
        if (!c || !g) return;
        s.rules.push({ id: rid(), c, g });
        s.spin.kept = true;
        break;
      }
      case 'drop':
        if (!host) return;
        s.rules = s.rules.filter((r) => r.id !== m.rid);
        break;
      case 'case': {
        if (!host) return;
        const text = clean(m.text, 40);
        const list = m.w === 'c' ? s.conds : m.w === 'g' ? s.gages : null;
        if (!text || !list || list.length >= MAX_CASES || list.some((x) => x.t.toLowerCase() === text.toLowerCase())) return;
        list.push(m.w === 'g' ? parseGage(text) : { t: text });
        s.spin = null; // the wheels change: no half-finished spin
        break;
      }
      case 'lists':
        if (!host) return;
        s.conds = COND.slice();
        s.gages = GAGE.slice();
        s.spin = null;
        break;
      case 'plus': {
        if (s.phase !== 'game' && s.phase !== 'recap') return;
        if (!s.players.some((p) => p.id === m.pid) || !s.rules.some((r) => r.id === m.rid)) return;
        const d = m.d === -1 ? -1 : 1;
        count(m.pid, m.rid);
        s.counts[m.pid][m.rid] = Math.max(0, Math.min(99, s.counts[m.pid][m.rid] + d));
        s.last = { by: id, pid: m.pid, rid: m.rid, d, at: Date.now() };
        break;
      }
      case 'start':
        if (!host || !s.rules.length) return;
        s.phase = 'game';
        s.since = Date.now();
        break;
      case 'end':
        if (!host || s.phase !== 'game') return;
        s.phase = 'recap';
        break;
      case 'again': // same rules, counts back to zero, a new game
        if (!host) return;
        s.phase = 'game';
        s.counts = {};
        s.auto = {};
        s.since = Date.now();
        break;
      case 'lobby':
        if (!host) return;
        s.phase = 'lobby';
        s.counts = {};
        s.auto = {};
        break;
      case 'auto': {
        // a Lagon's own automatic counts, once per match; it can only count for itself
        if (s.phase !== 'game' && s.phase !== 'recap') return;
        const matchId = clean(m.matchId, 64);
        if (!matchId || (Object.hasOwn(s.auto, id) && s.auto[id] === matchId) || typeof m.counts !== 'object' || !m.counts) return;
        for (const r of s.rules) {
          const n = m.counts[r.id];
          if (r.c.auto && Number.isInteger(n) && n > 0) {
            count(id, r.id);
            s.counts[id][r.id] = Math.min(99, s.counts[id][r.id] + n);
          }
        }
        s.auto[id] = matchId;
        break;
      }
      case 'kick':
        if (!host || m.pid === id) return;
        s.players = s.players.filter((p) => p.id !== m.pid);
        delete s.counts[m.pid];
        for (const w of this.ctx.getWebSockets(m.pid)) w.close(4001, 'kicked');
        break;
      case 'leave':
        s.players = s.players.filter((p) => p.id !== id);
        delete s.counts[id];
        if (s.host === id && s.players.length) s.host = (s.players.find((p) => p.on && p.id !== id) || s.players[0]).id;
        ws.close(1000, 'left');
        await this.save();
        this.broadcast(ws);
        return;
      default:
        return;
    }
    if (JSON.stringify(s) === before) return; // nothing changed (a +1 already at 0 / 99…): no write
    await this.save();
    this.broadcast();
  }

  async webSocketClose(ws) {
    this.lastMsg.delete(ws);
    const s = await this.load();
    if (!s) return;
    const [id] = this.ctx.getTags(ws);
    const still = this.ctx.getWebSockets(id).some((w) => w !== ws);
    if (!still && s.host === id) {
      const next = s.players.find((p) => p.id !== id && this.ctx.getWebSockets(p.id).some((w) => w !== ws));
      if (next) s.host = next.id;
    }
    await this.save();
    this.broadcast(ws);
  }

  async webSocketError(ws) {
    await this.webSocketClose(ws);
  }
}

// routes /gages/<CODE> to the room's Durable Object
export function gagesRoute(req, env, url) {
  const code = (url.pathname.split('/')[2] || '').toUpperCase();
  if (!CODE_RE.test(code)) return new Response('code', { status: 400 });
  const stub = env.ROOMS.get(env.ROOMS.idFromName(code));
  const u = new URL(req.url);
  u.pathname = '/gages/' + code;
  return stub.fetch(new Request(u, req));
}
