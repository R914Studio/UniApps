# UniAcademy

Registration and management for sports academies: academies, staff with roles, players with photos, teams, a training and match schedule, and attendance.

| Folder | What |
|---|---|
| [Backend/](Backend/) | Convex: database, sign-in, server functions (all permission checks) |
| [Shared/](Shared/) | The screens every version uses (React + TypeScript), English and Arabic |
| [Web-App/](Web-App/) | The web page (hosted on Vercel) |
| [Windows-App/](Windows-App/) | The Windows program (Tauri), works offline (step 6) |
| [docs/](docs/) | The specification |

Later: `iPad-App/` and `Android-App/`, from the same shared screens.

See [docs/specification.md](docs/specification.md) for what it does and the build plan.

## Status

**Step 1 done:** sign up / sign in (email + password), create academies, academy details, colours and logo, staff with roles (Owner, Admin, Coach, Registrar, Viewer), invitations by email, handing over ownership, leaving and deleting an academy. English and Arabic (right-to-left).

**Step 2 done:** players. Registering (basics, contact & guardians, sport details that fit the academy's sport, medical, registration number), photos (upload, camera, paste or drag, cropped to a square), finding a person already in UniAcademy while registering, a person shared between academies, the player list (search by name, number or phone; active / archived; boys / girls), the profile, editing, archiving and deleting. Medical details are hidden from Viewers.

**Step 3 done:** teams (coaches see their teams' players), venues, the players table (columns and order from Settings, sort by any column, or cards), three colours and three looks (dark, light, coloured), and a side menu.

Next: step 4, the schedule and attendance.

## Running it on this PC

Double-click **`run.bat`**. It starts a local Convex backend (no account needed) and opens the web page at http://localhost:5280.

By hand, in two terminals from this folder:

```
set CONVEX_AGENT_MODE=anonymous
cd Backend && npx convex dev     # the backend, at http://127.0.0.1:3210
npx vite Web-App                 # the web page, at http://localhost:5280
```

`npm test` runs the end-to-end tests against the local backend (it must be running); `npm run typecheck` checks all the TypeScript.

The local backend is for building and testing; its data stays on this PC.

## The online backend

Real data lives in Convex: project **uniacademy** in Rafed's personal team, deployment **production** (Europe, Ireland). Its dashboard is at https://dashboard.convex.dev/t/rafed-alwani/uniacademy.

- **Use it:** double-click **`run-online.bat`** (or `npm run web:online`). The web page opens at http://localhost:5281 and talks to the online backend. It can run beside the local one.
- **Update it** after changing the backend: `npm run deploy`.
- Two files on this PC hold its settings; git ignores both, and they aren't in the repository: `Backend/.env.production.local` (the deploy key, which allows `npm run deploy`) and `Web-App/.env.online.local` (the backend's address). On another PC, make a new deploy key with `npx convex deployment token create <name> --deployment rafed-alwani:uniacademy:production --save-env .env.production.local` from `Backend`.
- `TRUST_UNVERIFIED_EMAILS` is **not** set online, so until email confirmation (below) is added, staff can't accept invitations there. The test-data tool (`devSeed`) refuses to run there too.

## Before going fully online

- ~~Link a Convex account and deploy to the cloud.~~ Done (see above).
- Switch sign-in to Convex Auth's **emailPassword** method with **Resend** (confirmed emails, password reset by email) and add **Google** sign-in; then remove the `TRUST_UNVERIFIED_EMAILS` setting, which only exists so invitations can be accepted locally without an email service.
- Host the web page on Vercel.
- Serve player photos through short-lived signed links (spec §12). For now they use Convex's file links, which can't be guessed but don't expire.
