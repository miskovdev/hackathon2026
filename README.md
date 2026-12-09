# Waypoint — skill-gap & learning-path planner

Vue 3 + Rust (axum) + SQLite. Everything you see in the UI — skills, 22 goal templates, users, plans, progress,
movies, videos, articles, playlists, the change log — is served by the API and stored in the database.

```
frontend/   Vue 3 (<script setup>), Vite, Pinia, vue-router
backend/    Rust: axum 0.7, sqlx (SQLite), reqwest, tokio
.env        configuration (AI server + key live here; git-ignored)
```

## Run it

Prerequisites: Rust (stable), Node 18+.

```bash
# 1. build the UI
cd frontend && npm install && npm run build && cd ..

# 2. start the API (also serves the built UI)
cd backend && cargo run --release
# → http://localhost:8080
```

Dev mode with hot reload: `cd backend && cargo run` and, in another terminal, `cd frontend && npm run dev`
(→ http://localhost:5173; Vite proxies `/api` to :8080). For dev, comment out `STATIC_DIR` in `.env`.

On first start the backend creates `waypoint.db`, applies the migration and seeds the catalog and the demo team
(Maya, Jonas, Priya, …). **Reset demo** in the UI (or `POST /api/admin/reset`) restores the seed data.

## Configure the AI server

Edit `.env` in the project root:

| Variable | Meaning | Default |
|---|---|---|
| `AI_PROVIDER` | `openai` (any OpenAI-compatible server: OpenAI, OpenRouter, vLLM, Ollama, LM Studio, Azure proxy) or `anthropic` | `openai` |
| `AI_BASE_URL` | Base URL of the server | `https://api.openai.com/v1` |
| `AI_MODEL` | Model name | `gpt-4o-mini` |
| **`AI_API_KEY`** | **Your key — empty in the delivered `.env`** | *(empty)* |
| `AI_TIMEOUT_SECS` | Per-call timeout | `20` |
| `AI_JSON_MODE` | Send `response_format: json_object` (set `false` if your server rejects it) | `true` |
| `AUTO_ENRICH`, `VIDEO_MAX_AGE_YEARS`, `ENRICH_TTL_DAYS`, `ENRICH_TIMEOUT_SECS` | Fresh-content behaviour (see below) | `true`, `3`, `30`, `60` |
| `BIND_ADDR`, `DATABASE_URL`, `STATIC_DIR`, `CORS_ORIGIN`, `RUST_LOG` | See `.env` | |

The key is read only by the backend. It is never sent to the browser, never logged, never stored in the database
and never included in error messages (the config type redacts it in `Debug`). `.env` is git-ignored; `.env.example`
is the committed template.

### What the agent does, and what happens when the LLM fails

* **Where the LLM is used:** "Who do you want to become?" (free text → a goal; for careers outside tech it drafts a
  skill list, capstone, videos, films and a music theme), "Explain this skill" and the coach chat.
* **Guard rails:** model output must be JSON and is validated (known goal ids, known skill ids, level ranges).
  Anything invalid is dropped or rejected. Plan numbers (hours, weeks, phases, fit %) always come from the
  deterministic planner, never from the model. Article URLs written by the model are ignored (search links are used).
* **Failure behaviour:** timeout / HTTP error / garbage → retry once → deterministic rule-based fallback.
  Responses are `{ data, source: "model" | "fallback", error }`, and the UI says which one answered and why.
  With no key configured the agent runs in fallback mode permanently.
* **Newer models (gpt-5 family, o-series):** requests send only `model` + `messages` (+ `response_format`), because these
  models reject `temperature`/`max_tokens` with HTTP 400. If a server rejects `response_format` the call is retried
  once without it. Reasoning models can be slow — raise `AI_TIMEOUT_SECS` (e.g. 60) if you see "model timed out".
* **Diagnosing errors:** when the provider answers with an error, the UI/`error` field shows its message
  (e.g. `model returned HTTP 400: Unsupported parameter …`), with your key redacted and the text truncated.
* **Test the fallback:** tick *Simulate LLM outage* in the Goal or Coach UI, or just leave `AI_API_KEY` empty.

## Fresh content from the AI (videos, articles, films, playlists)

With `AI_API_KEY` set, Waypoint asks the model for **recent** content for every role — template roles and any career the
agent generates (cook, nurse, electrician …) — and stores the *verified* result in the database (`goal_content`):

| Kind | What the model gives | What the backend verifies before saving |
|---|---|---|
| Videos | a precise YouTube search query (never an id) | search → real, embeddable video (oEmbed) → **publish date read from the watch page must be inside the window**; first tries YouTube's own "uploaded this year" filter |
| Articles | title + URL | https only, public hosts only (no localhost/private IPs), page must load; otherwise it becomes a labelled "Search" link |
| Films & series | title, year, why | sanity checks (year range, duplicates) |
| People to follow | name, platform, profile URL, why | profile page must load; otherwise a labelled search link for that person |
| Playlists | Spotify playlist id + mood | Spotify oEmbed must know the playlist; invalid ids are dropped |

* **When it runs:** automatically in the background the first time a role is opened (and again after `ENRICH_TTL_DAYS`);
  *Refresh with AI* (Overview → Discover) and *Refresh all roles* (Team & skills → Content library) force it.
  `POST /api/content/enrich {userId | goalKey | all}`, status at `GET /api/content/status`.
* **Freshness:** videos older than `VIDEO_MAX_AGE_YEARS` (default 3) are hidden once their real publish date is known; if the
  date can't be read, a year in the title ("RailsConf 2013") is used. Classic talks are flagged *evergreen* in the seed and
  exempt. If nothing fresh is known (no key / offline) the library is shown rather than nothing, each card with its year.
* **Failure:** if the model or the network fails, the run is marked `failed` (message shown in the UI), the previous content
  stays, and the built-in library keeps working; failed runs retry after an hour.
* **Careers outside tech:** any profession is in scope. The planner prompt forbids refusing, "I'd like to be a nurse" /
  "switch to teaching" style wishes are routed to the career planner (also from the coach chat), and the result is a skill
  list, a 3–4 stage career ladder, a capstone, videos, films and a matching music theme — editable before the path is created.
  Without a key a generic starter plan is offered (labelled as such) plus curated blueprints for cook, photographer, teacher, writer.

## People to follow

Every goal shows 3–5 creators, newsletters or blogs. Curated lists per track (backend, frontend, AI, DevOps, data, mobile, QA,
leadership) and per curated career (cook, photographer, teacher, writer) live in the `influencers` table; the agent's
verified picks for the specific goal come first. For a profession with nothing curated and no AI key, the section shows
labelled search cards (YouTube channels, Instagram, podcasts) rather than unrelated tech creators. Handles in the seed list
were written from memory and are not re-checked at runtime unless the AI refresh runs, so treat them as starting points.

## Videos and music

* **YouTube** — every video card shows the real thumbnail (`i.ytimg.com/vi/<id>/hqdefault.jpg`), a direct
  `youtube.com/watch?v=<id>` link, and plays inline in the privacy-friendly `youtube-nocookie.com` embed when clicked.
  Seeded videos use verified video IDs. Videos that have no ID yet (e.g. those proposed by the model for a new career)
  are resolved server-side: search → candidate IDs → oEmbed check that the video exists/is embeddable → cached in
  `video_cache` (negative results cached for 24 h) and written back to the goal. If resolution is impossible the
  card degrades to an honestly-labelled "Search on YouTube" link instead of a broken player.
* **Playlist health** — every playlist id is checked against Spotify's public oEmbed endpoint when recommendations load (cached in `playlist_status`:
  valid for a week, missing for a day). Playlists Spotify reports as not found are hidden automatically; if Spotify can't be reached they are kept.
* **Spotify** — each goal has a `theme` (focus, calm, energetic, jazz, …) chosen from the template, or by the model
  for custom careers. Playlists live in the `playlists` / `playlist_themes` tables and are shown as embedded
  Spotify players; a cook gets *Dinner Jazz*, an AI engineer gets focus/electronic lists, and so on.

## API (all under `/api`)

| | |
|---|---|
| `GET /health`, `GET /bootstrap` | status (incl. whether AI is configured, never the key) and the full catalog |
| `GET/POST /users`, `GET/PUT/DELETE /users/:id` | user management |
| `PUT/DELETE /users/:id/skills/:sid`, `POST /skills/custom` | skill profile, custom skills |
| `PUT /users/:id/goal`, `PUT/DELETE …/goal/targets/:sid`, `PUT …/goal/pace`, `POST …/goal/reset`, `POST …/goal/preview` | goal, gap editing (add/remove skills), pace, reset, preview |
| `GET /users/:id/goal-options?direction=` | vertical / horizontal / new-stack / project moves |
| `GET /users/:id/gaps`, `/plan`, `/weekly-hours`, `/recommendations?skillId=` | analysis, learning path, content |
| `POST /users/:id/steps/:step/toggle` | progress; plan changes are recorded in the change log |
| `POST /users/:id/whatif`, `/whatif/apply` | "what happens if the path changes" |
| `GET /team/matrix` | team skill matrix |
| `GET /content/status`, `POST /content/enrich` | AI-curated content library: status/totals, start a refresh (`userId`, `goalKey` or `all`) |
| `POST /agent/interpret-goal`, `/agent/explain-skill`, `/agent/chat` | the agent |
| `POST /admin/reset` | restore demo data |

## Tests

```bash
cd backend && cargo test      # 37 tests: planner engine, agent (fallback, validation, key redaction), YouTube parser, API
```

The API tests include a parity test that pins the planner's numbers to those of the original JS demo.

## Notes / limitations

* The model path was verified against a mock OpenAI-compatible server (success, garbage output, wrong ids, HTTP 500,
  hang, key leakage) but not against a live provider — that needs your key.
* The live YouTube resolver and date check read YouTube's public pages (best effort). They were tested against a fake YouTube
  server (freshness rules, fallbacks) but not against live YouTube from the build sandbox. If YouTube changes its markup or
  blocks the server, videos degrade to "Latest uploads" search links (filtered to the last year) instead of breaking.
* Seed videos have no stored dates; they are dated on first view (cached) and hidden if older than the window.
* Cost: a refresh is one LLM call per role (~22 for "Refresh all") plus a few HTTP checks per item.
* The Synthwave and Indie Folk playlists are third-party; "Coding Mode" is a Spotify Radio playlist.
* A few seeded videos have no verified channel name; it is filled in from oEmbed when the card loads.
