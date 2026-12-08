# Lagon — instructions for Claude

Lagon is a "notch" bar at the top of the Windows screen (Tauri 2 + Rust, a C# helper, an HTML/CSS/JS
page). It belongs to the user, who shares it for free with friends via
https://linor240.github.io/lagon/ and ships updates through GitHub Releases (auto-update).

## The user

- Writes in **French**: always answer in French, simply, without jargon (not a developer). Say what
  changes *for them*, what was checked and what wasn't.
- Twitch streamer and Valorant player (Immortal). Cares a lot about **performance** in games and about
  a clean look. Test with *their* real cases (long names, Immortal leaderboard, live stream), not only
  with nice demo data.
- Likes short iterations: build → install on their PC → they look → adjust → publish when they say so.

## Hard rules

- **Never type a secret** (API key, token, password, client secret) anywhere, never print or read the
  content of `%APPDATA%\Lagon\*.dat` or `%USERPROFILE%\.tauri\lagon-updater.key`. The user pastes
  secrets themself (in Lagon's fields, or a terminal tab for `wrangler secret put`).
- **Publishing needs the user's go-ahead** each time ("publie", "on publie"): GitHub release, site
  push, relay deploy. Local builds and installs on their PC are fine without asking.
- Moving the user's mouse / clicking on their screen (computer use): ask first, keep it short, move
  the mouse away after.
- Accepting licences / terms, creating accounts: the user does it.
- Lagon is **open source** (MIT, `LICENSE`) since 2026-12-08: the source repository at the project
  root is pushed to the **public** `linor240/lagon-app`, so every push is public for good — check
  for secrets, the user's family name and personal data first. The site lives in the separate
  `linor240/lagon` (never push the source there). Two separate repositories, see `docs/git.md`. Commits use the GitHub noreply
  identity, never the user's e-mail.
- Nothing may touch a game's process (no injection, memory reading, input simulation): Vanguard.
- Respect the decisions in `docs/decisions.md` (Valorant: one personal key per user; Discord: sender
  name only, never message text; updater key never published…).

## How to work

### 1. Plan, then use sub-agents according to the task's size

Keep the main conversation for decisions, edits and talking to the user. Delegate reading and
checking to sub-agents to save tokens:

| Task | Who does it |
|---|---|
| One-line answer, small edit in a known place | do it directly, read only the lines you need (`Grep` + `Read` with offset/limit) |
| "Where is / how does X work" across several files | **Explore** sub-agent, `model: sonnet` (or `haiku` for a plain file search), ask for a compact answer with line numbers |
| Reading external docs / APIs (Discord, HenrikDev, OBS…) | **web-fetch** sub-agent with precise questions |
| Several independent questions | several sub-agents **in parallel**, `run_in_background: true`, keep working meanwhile |
| A feature touching Rust + page + helper | do it in the main conversation (edits need the context), but survey first with one Explore agent if the area is unfamiliar |
| End-of-task review | a **general-purpose** sub-agent, `model: sonnet` (see 3) |

Write large patches to a script in the scratchpad (Python with `assert s.count(old) == 1`) rather
than huge heredocs (they break in Bash). Read `docs/` first instead of re-reading big files.

### 2. Build and check

Follow `docs/testing.md`: compile (`cargo check`, `node` syntax check), then the browser preview
(`site\update-demo.ps1` + local server + built-in browser, with realistic extreme data), then the
real app on the PC (`docs/release.md`: build, silent install, version check). Raise the version in
`tauri.conf.json` **and** `Cargo.toml` for anything that may be published.

### 3. Review every finished task

Before telling the user it's done, review what was just changed:

- **Small change** (a few lines): self-review against the checklist below.
- **Anything bigger**: start a `general-purpose` sub-agent (`model: sonnet`) and tell it to review
  `git diff` (run in the project root) with what the change is meant to do and this checklist; ask it
  to report only real problems with file:line. Fix what is confirmed, mention the rest.

Checklist:
- lock never held while emitting / calling the window; new loops idle when their widget is off or
  Lagon is paused;
- new command: function + `generate_handler!` + `bridge.js` wrapper; new event: `on…` in bridge.js;
- new setting: default + `valid()` in settings.rs, control in the page, side effects in
  `change_setting`; `docs/settings.md` updated;
- page: network text via `textContent`; no TDZ (shared `let` at the top); `sendSizes` and CSS widths
  in sync; tiles `min-width: 0`; it works when the state is `null` (demo stub);
- performance: nothing polling or animating while hidden or unused;
- secrets: none in code, logs, the page or the public site/demo;
- French texts for the user, short and clear;
- docs in `docs/` still true (update them in the same task).

### 4. Wrap up

Commit the finished, checked task in the source repository and `git push` to the public source repository
(`docs/git.md`: French message, version if changed). Tell the user in French what changed for them, what was verified (and how), what
wasn't, and ask before publishing. Record durable decisions in `docs/decisions.md`. Update
[`SUIVI-LOTS.md`](SUIVI-LOTS.md) (French, for the user) whenever a batch item starts, is done,
installed or published, or a new request joins a batch.

## Documentation index (`docs/`)

| File | Read it when |
|---|---|
| [architecture.md](docs/architecture.md) | first: the pieces, how page / app / helper talk, global rules |
| [backend.md](docs/backend.md) | touching `src-tauri\src\` (sections of main.rs, loops, commands, events) |
| [renderer.md](docs/renderer.md) | touching `renderer\` (structure, app.js sections, what must stay in sync) |
| [helper.md](docs/helper.md) | touching the C# helper (stdin commands, stdout messages) |
| [settings.md](docs/settings.md) | adding or changing a setting |
| [site-and-relay.md](docs/site-and-relay.md) | the public site, the demo stub, the Cloudflare relay |
| [testing.md](docs/testing.md) | checking a change (preview tricks, real app, computer use) |
| [release.md](docs/release.md) | building, installing, publishing a version, site screenshots |
| [git.md](docs/git.md) | the two repositories (open-source app / site), when and how to commit |
| [decisions.md](docs/decisions.md) | why things are the way they are, bugs not to bring back |
| [SUIVI-LOTS.md](SUIVI-LOTS.md) (root, French) | what's planned, in progress, done, published (testers' batches + ideas) |

`README.md` (project root) is the human-facing overview; keep its publishing section in line with
`docs/release.md`.

## Quick facts

- Project: `%USERPROFILE%\Desktop\Lagon app` · installed copy `%LOCALAPPDATA%\Lagon\Lagon.exe` ·
  data `%APPDATA%\Lagon\` · build dir `%LOCALAPPDATA%\lagon-build`.
- Current version: see `src-tauri\tauri.conf.json` (0.23.1 published on 2026-12-06).
- GitHub: `linor240/lagon` (site + releases), `gh` at
  `%LOCALAPPDATA%\Microsoft\WinGet\Links\gh.exe`, signed in.
- Relay: https://lagon-relay.lagon-app.workers.dev (`relay\`, `npx -y wrangler@4 …`).
- Discord app id `1573795405190144130` (public); owner + up to 50 testers.
- Shells: PowerShell 7 is the main shell; Bash (Git Bash) also available. Paths contain a space:
  always quote them.
