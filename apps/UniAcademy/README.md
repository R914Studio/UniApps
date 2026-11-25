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

## Before going online

- Link a Convex account (`npx convex login`) and deploy to the cloud.
- Switch sign-in to Convex Auth's **emailPassword** method with **Resend** (confirmed emails, password reset by email) and add **Google** sign-in; then remove the `TRUST_UNVERIFIED_EMAILS` setting, which only exists so invitations can be accepted locally without an email service.
- Host the web page on Vercel.
- Serve player photos through short-lived signed links (spec §12). For now they use Convex's file links, which can't be guessed but don't expire.
