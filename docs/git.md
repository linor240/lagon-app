# Git: two separate repositories

| Repository | Folder | Where | Contents |
|---|---|---|---|
| **source** (public, open source, MIT) | project root `%USERPROFILE%\Desktop\Lagon app` | `origin` = `github.com/linor240/lagon-app` (created 2026-11-22, made public 2026-12-08) | app code, interface, helper, relay, docs |
| **site** (public) | `site\` | `github.com/linor240/lagon`, GitHub Pages | the website + demo; releases (installers) are attached to it |

They never mix:

- The root `.gitignore` excludes `site/`: the source repository doesn't contain the website, and the
  site repository (its own `.git` inside `site\`) is untouched. GitHub Pages only builds what is
  pushed to `linor240/lagon`, so committing in the source repository **can't break the site or the
  demo**.
- The demo reaches the site only through `site\update-demo.ps1` (copy of `renderer\`) followed by a
  commit/push **in `site\`** (see release.md).
- The source repository's only remote is `linor240/lagon-app`, **public** since 2026-12-08 (the
  user made Lagon open source, MIT licence in `LICENSE`). Everything pushed there is visible to
  anyone, immediately and for good: check every commit for secrets, the user's family name and
  personal data before pushing. Never add or switch to `linor240/lagon` (it could replace the
  website).

Also excluded (`.gitignore`): builds (`dist/`, `Lagon.exe`, `helper/LagonHelper.exe`,
`src-tauri/target/`, `src-tauri/gen/`), `relay/.wrangler/`, and any secret file pattern (`*.dat`,
`*.key`, `*.pem`, `.env*`). Secrets live outside the project anyway.

## Identity

Both repositories commit as `linor240` with the GitHub **noreply** address
`359338016+linor240@users.noreply.github.com` (set per repository with `git config`). Never use the
user's e-mail.

## When to commit (source repository)

- The user asked for commits ("sauvegarde le code") — commit at the end of each finished task that
  was built and checked, with a French message saying what changed for the user, and the version if
  it changed (e.g. `0.7.7 : …`). End the message with the attribution line the session asks for.
- Then `git push` (part of saving, no need to ask; the repository is public, so check the diff
  for secrets first). Publishing to the site or a release still needs the user's go-ahead.
- Before committing: `git status` (nothing from `dist/`, no `.exe`, no secrets).
- Don't commit half-done work; don't rewrite history; no `--force`.

## Reviews

With the repository, a review sub-agent can be told to read `git diff` (uncommitted work) or
`git diff HEAD~1` / `git show <commit>` instead of a list of files.

## Useful commands

```powershell
git status --short
git diff                 # what changed since the last commit
git log --oneline -10
git add -A; git commit -m "0.7.7 : …"
git push                 # to the public linor240/lagon-app
```
