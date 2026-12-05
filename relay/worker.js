// Lagon relay (Cloudflare Worker): keeps the Discord app's secret so Lagon never ships it.
// It only turns the code Discord gives Lagon (after the user clicks "Authorize") into an access
// token, and refreshes that token later. Nothing is stored here.
//   POST /discord/token    {"code": "..."}           -> Discord's token answer
//   POST /discord/refresh  {"refresh_token": "..."}  -> Discord's token answer
//   /gages/<CODE> (WebSocket)                         -> a Gages room, see gages.js
// Settings: DISCORD_CLIENT_ID and DISCORD_REDIRECT in wrangler.toml, DISCORD_CLIENT_SECRET as a
// secret (wrangler secret put DISCORD_CLIENT_SECRET), never in a file.

import { Room, gagesRoute } from './gages.js';
export { Room };

const json = (data, status = 200) =>
  new Response(JSON.stringify(data), { status, headers: { 'Content-Type': 'application/json', 'Cache-Control': 'no-store' } });

export default {
  async fetch(req, env) {
    const url = new URL(req.url);
    if (url.pathname === '/' && req.method === 'GET') return json({ ok: true, service: 'lagon-relay' });
    if (url.pathname.startsWith('/gages/')) return gagesRoute(req, env, url);
    if (req.method !== 'POST') return json({ error: 'method' }, 405);
    if (!env.DISCORD_CLIENT_ID || !env.DISCORD_CLIENT_SECRET) return json({ error: 'not configured' }, 503);

    let body;
    try {
      body = await req.json();
    } catch {
      return json({ error: 'json' }, 400);
    }

    let form;
    if (url.pathname === '/discord/token' && typeof body.code === 'string' && /^[A-Za-z0-9]{10,64}$/.test(body.code)) {
      form = { grant_type: 'authorization_code', code: body.code };
      if (env.DISCORD_REDIRECT) form.redirect_uri = env.DISCORD_REDIRECT;
    } else if (url.pathname === '/discord/refresh' && typeof body.refresh_token === 'string' && /^[A-Za-z0-9._-]{10,200}$/.test(body.refresh_token)) {
      form = { grant_type: 'refresh_token', refresh_token: body.refresh_token };
    } else {
      return json({ error: 'request' }, 400);
    }
    form.client_id = env.DISCORD_CLIENT_ID;
    form.client_secret = env.DISCORD_CLIENT_SECRET;

    const r = await fetch('https://discord.com/api/oauth2/token', {
      method: 'POST',
      headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
      body: new URLSearchParams(form),
    });
    let data;
    try {
      data = await r.json();
    } catch {
      return json({ error: 'discord' }, 502);
    }
    // pass on only what Lagon needs
    const { access_token, refresh_token, expires_in, scope, token_type, error, error_description } = data;
    return json({ access_token, refresh_token, expires_in, scope, token_type, error, error_description }, r.status);
  },
};
