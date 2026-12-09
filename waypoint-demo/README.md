# Waypoint — demo UI

Static front-end demo (HTML + CSS + vanilla JS, no build step, no dependencies).

## Run
Open `index.html` in a browser. Or serve the folder: `python3 -m http.server 8000` → http://localhost:8000

## Covers the five core capabilities
| Capability | Where |
|---|---|
| Skill profile | **Skill profile** — levels, years, role, goal; **Team & skills** manages users |
| Gap analysis | **Gap analysis** — from `skills.json` graph; add / remove / re-level skills |
| Learning path | **Learning path** — phased steps, hours, ETA at your pace |
| Progress check | **Progress** — next step, what-if preview, path change log |
| Agent feature | **Coach** drawer, "Who do you want to become?", "Why?" on gaps. Retry → rule-based fallback on failure |

## Agent
`js/agent.js` ships a **simulated** model so the demo works offline with no keys.
To use a real LLM set `WP.config = { endpoint: 'https://your-backend/agent' }` before `agent.js` loads
(POST `{task, payload, context}` → JSON in the same shape as the simulated answers).
"Simulate LLM outage" toggles the fallback path for the video.

## Layout
`js/skills.js` skill graph · `js/catalog.js` goals + recommendations · `js/engine.js` domain logic ·
`js/seed.js` demo users + storage · `js/agent.js` agent + fallback · `js/app.js` UI

**Off-tech goals:** try “I want to become a cook” (curated blueprint) or any other career (generic starter plan; also what you get during a simulated outage). Discover lives at the bottom of Overview.

Demo data is fictional. Video/movie links open searches; article links go to official docs.
