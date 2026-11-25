# UniApps

All my apps in one place, in one git repository (`github.com/R914Studio/UniApps`). Each app lives in its own folder under `apps/`,
and each version of an app (Windows, web, iPad, iPhone) in its own folder inside it.

## Apps

| App | What it does | Tech | Status | Folder |
|---|---|---|---|---|
| **UniTV** | IPTV player (Xtream, EPG, movies) for Windows and iPad | Rust, Swift (iPad) | In development | `apps/UniTV` |
| **UniDown** | Download videos and images from public links and social media | Python (FastAPI), Swift (iPad, iPhone) | In development | `apps/UniDown` |
| **UniView** | Fast, fully offline image viewer | Rust | Early development | `apps/UniView` |
| **UniErase** | _To be described_ | — | Planned | `apps/UniErase` |
| **UniSafe** | Encrypted protected folder: two hidden safes, a wipe password, a virtual drive | Rust (Windows) | In development | `apps/UniSafe` |
| **UniAcademy** | Sports academy registration: academies, staff roles, players, teams, schedule, attendance | Convex, React (web), Tauri (Windows) | Early development | `apps/UniAcademy` |

Status values: **Planned** → **Early development** → **In development** → **Released**.
When an app changes status, update this table. Don't move its folder.

## Downloads

The Windows installers are on the [Releases page](https://github.com/R914Studio/UniApps/releases), one release per app and version (for example `unitv-v0.1.0`). Each app's `Windows-App/installer/build-installer.ps1` builds a new one; installers themselves aren't kept in the repository.

## Design

All apps follow one design language, based on **UniView**: dark green for structure, golden yellow for what's active.
See [docs/design-language.md](docs/design-language.md). Color values for code are in [shared/design/tokens.json](shared/design/tokens.json).

## Folders

| Folder | Purpose |
|---|---|
| `apps/` | One folder per app, built or planned |
| `shared/` | Icons, branding and code used by more than one app |
| `docs/` | Notes that cover all apps: naming rules, roadmap |
| `ideas/` | Rough notes for apps not started yet |

## Rules

- Every app, built or planned, stays in `apps/`. Status is tracked in the table above, not by moving folders.
- This whole folder is one git repository. Don't run `git init` inside an app folder.
- Build workflows (GitHub Actions) live in `.github/workflows/` at the top, named `<app>-<version>.yml`.
