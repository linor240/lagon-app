# Git: two separate repositories

| Repository | Folder | Where | Contents |
|---|---|---|---|
| **source** (private) | project root `C:\Users\kasmi\Desktop\Lagon app` | `origin` = **private** `github.com/linor240/lagon-app` (created 2026-11-22) | app code, interface, helper, relay, docs |
| **site** (public) | `site\` | `github.com/linor240/lagon`, GitHub Pages | the website + demo; releases (installers) are attached to it |

They never mix:

- The root `.gitignore` excludes `site/`: the source repository doesn't contain the website, and the
  site repository (its own `.git` inside `site\`) is untouched. GitHub Pages only builds what is
  pushed to `linor240/lagon`, so committing in the source repository **can't break the site or the
  demo**.
- The demo reaches the site only through `site\update-demo.ps1` (copy of `renderer\`) followed by a
  commit/push **in `site\`** (see release.md).
- The source repository's only remote is the **private** `linor240/lagon-app` (online backup,
  visible to the user only; anonymous visitors get a 404). Never add or switch to `linor240/lagon`
  (public: it would publish the code and could replace the website), and never make `lagon-app`
  public without the user asking.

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
- Then `git push` (private backup; part of saving, no need to ask). Publishing to the public site
  still needs the user's go-ahead.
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
git push                 # to the private linor240/lagon-app
```
