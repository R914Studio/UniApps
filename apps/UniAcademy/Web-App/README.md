# UniAcademy — Web app

The web page: the shared screens (`../Shared`) in a browser, connected live to the backend. It will be hosted on Vercel.

- `src/main.tsx`: starts the app (sign-in, top bar, pages)
- `index.html`, `public/`: the page and its icon
- `.env.local` (not in git): which backend to use; locally `VITE_CONVEX_URL=http://127.0.0.1:3210`

Run it from `apps/UniAcademy` with `npx vite Web-App` (or `run.bat`), at http://localhost:5280.
