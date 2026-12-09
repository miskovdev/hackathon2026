# Demo UI (plain HTML/CSS/JS)

The thin demo layer for the video: one page, no framework, no build step, no dependencies.
All logic and state live in the Rust service; this folder is the interface.

## Run

Set `UI_DIST=../html` in `.env` (or in the shell), run `cargo run --release` in `backend/`,
and open `http://127.0.0.1:8080`. One port serves the API and this UI on the same origin.

Opening `index.html` from the file system will not work: the UI calls `/api/...` on the same
origin, so the service must serve it. There is no CORS configuration to add.

## Files

- `index.html` — seven numbered sections: goal matcher, goal/roles, skill profile, gap,
  path + diff, agent coach, study kit.
- `css/styles.css` — the whole design system (tokens, light/dark, components).
- `js/api.js` — the only place any endpoint is called; it knows exactly `contract.md`.
- `js/content.js` — curated study kit (videos, movies, articles, two verified Spotify
  playlist embeds) keyed to skill ids and role themes. Static demo data, not an endpoint.
- `js/app.js` — rendering and the demo flow. Prefill demo data creates Alex (frontend,
  moving vertical into senior backend) and Sam (backend, moving horizontal into AI)
  through the existing endpoints.

Every call in the UI is an endpoint from `contract.md`; the UI invents none.
