# UniAcademy — Backend

The Convex backend every version of UniAcademy talks to: the database, sign-in, and the server functions. **All permission checks happen here** (docs/specification.md §3), so no version of the app can do more than its user's role allows.

- `convex/schema.ts`: the tables
- `convex/model.ts`: roles and what each may do, sports, and the "who is calling" checks
- `convex/auth.ts`, `convex/users.ts`: sign-in and accounts
- `convex/academies.ts`: academies
- `convex/staff.ts`: staff, roles and invitations
- `tests/`: end-to-end tests against a running backend (`npm test` from `apps/UniAcademy`)

While developing it runs on this PC with no Convex account: `npx convex dev` here starts a local backend at http://127.0.0.1:3210, keeping its data in `.convex/` (not in git).
