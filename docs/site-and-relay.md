# Website, demo and relay

## Website (`site\`, public)

- Its **own git repository**: remote `https://github.com/linor240/lagon.git` (public), served by
  GitHub Pages at **https://linor240.github.io/lagon/**. The app's source code is **not** published:
  only `site\` and the release files (installer, .sig, latest.json).
- French. `index.html` sections: hero (live demo in an iframe + download button), `#fonctions`
  (feature cards), `#apercu` (closed-bar shots + a tabbed gallery `img\<name>.png`), "Léger,
  vraiment." (numbers), `#installer` (3 steps incl. the SmartScreen warning), `#faq`, footer with the
  non-affiliation notice (Riot, Twitch, Spotify; lyrics by LRCLIB).
- `site.css`: plum palette `#190019 #2B124C #522B5B #854F6C #DFB6B2 #F8E4D8` as CSS variables.
- `site.js`: `GITHUB_REPO = 'linor240/lagon'`; asks the GitHub API for the latest release and points
  every `.dl-link` to the asset matching `/setup\.exe$/`, writes `.dl-version`; gallery tabs; scales
  the demo on narrow screens (frame 800×456 like the app window, scaled on its 620 px open card);
  touch text.
- "Version X.Y.Z" also appears as fallback text in `index.html`: update it when publishing.
- Pages caches files ~10 min: check with `?x=<random>` or `fetch(url, {cache:'reload'})`.

## Demo (`site\demo\`)

- A copy of `renderer\` made by `site\update-demo.ps1` (not published: it's in `site\.gitignore`):
  empties `demo\` except `stub.js`, copies `renderer\*`, inserts `<script src="stub.js">` before
  `app.js`. **Run it after every change to `renderer\`** (also needed to preview changes locally).
- `stub.js` replaces `window.lagon` with a Proxy of fake data (invented song "Marée haute" by
  "Les Lagons", fake audio apps, jittering PC stats, Twitch, Valorant Diamond 1 + a Jett match
  using `img\agent-jett.png`). Unknown methods return `Promise.resolve(null)`, so new features must
  cope with `null` state. Discord / OBS widgets are off in the demo.
- Query: `?open=<page>` keeps the card open on that tab (`settings` opens the gear), `&cat=<cat>` a
  settings category, `?idle=1` = nothing playing (little face). Hovering the bar opens it.
- Never put real names, keys or the user's data in the stub: it is public.

## Relay (`relay\`, Cloudflare Worker, in the private source repository)

- `lagon-relay` at **https://lagon-relay.lagon-app.workers.dev** (Cloudflare account of the user,
  workers.dev subdomain `lagon-app`). Holds the **Discord client secret** so Lagon never ships it.
- `GET /` → `{ok:true, service:"lagon-relay"}`; `POST /discord/token {code}` and
  `POST /discord/refresh {refresh_token}` → forwards to `https://discord.com/api/oauth2/token` and
  returns only `access_token, refresh_token, expires_in, scope, token_type, error, error_description`.
  Stores nothing.
- **Gages rooms** (`gages.js`, 0.21.0): `wss://…/gages/<CODE>?id=&name=[&create=1]` → one Durable Object
  `Room` per code (binding `ROOMS`, SQLite storage = free plan, migration tag `v1` in wrangler.toml),
  WebSocket hibernation API (an idle room costs nothing; `ping` → `pong` auto-answered). Code: 6 chars
  without I O 0 1. The room state (players, host, owner, phase lobby|game|recap, rules ≤ 4, counts, wheel
  cases ≤ 24 each, spin) is stored and sent whole after every change; deleted by an alarm 12 h after the
  last change once nobody is connected. Host-only messages: spin, keep, drop, case, lists, start, end,
  again, lobby, kick; anyone: plus (±1, 0–99), leave; `auto` counts only for the sender, once per match.
  Limits: 10 players, names 24 chars, texts 40, messages 2 000 chars; `<>` and control chars removed.
  The creator (`owner`) gets the host role back when they reconnect.
- Local test: `npx -y wrangler@4 dev --port 8787` in `relay\` (local Durable Objects), then in the demo
  `localStorage.gagesRelay = 'ws://127.0.0.1:8787'` and `ws://127.0.0.1:8787` added to the demo's CSP
  (only in the demo copy, never in `renderer\`).
- `wrangler.toml` vars: `DISCORD_CLIENT_ID` (public app id), `DISCORD_REDIRECT = "http://localhost"`
  (also registered in the Discord portal). Secret `DISCORD_CLIENT_SECRET` set by the user with
  `npx wrangler secret put` — never in a file, never typed by the agent.
- Deploy from `relay\`: `npx -y wrangler@4 deploy` (already logged in on this PC; a new login opens
  the browser and the user approves).
- Quick health check: a fake code must answer **400 `invalid_grant`** (secret OK); `invalid_client`
  would mean a wrong secret.
