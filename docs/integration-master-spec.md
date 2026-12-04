# Master spec: universal-rate-limiter + three apps

**Repos (confirmed):** private `main`, push allowed — `IainHenn/co-todo`, `IainHenn/typing`, `IainHenn/tshirt-gallery`. One agent, one private worktree, one app. Do not commit on `main` or edit the other apps. Do not change this limiter unless a check/register bug blocks you; then stop and report.

**Goal:** Each backend calls the shared limiter instead of in-process buckets. Frontends keep calling their own API only.

## Limiter (already built)

Postgres + Redis, then the API (`cargo run` or Compose). Host defaults: API `:8080`, Postgres `:5000`, Redis `:6380` (this repo’s README / `.env.example`).

**Register** — `POST /limits`:

`application_name`, `route_name`, `method_name` (`GET|POST|PUT|PATCH|DELETE`), `refill_rate` (tokens/sec), `capacity` (burst). Both numbers are **0–100**. Success is **200** `{ "message": "success", "allowed": true }`. Check does **not** create missing rules.

**Check** — `POST /limits/check`:

`ip`, `application_name`, `route_name`, `method_name`. **200** `{ "allowed": true|false, "message": "success" }`. **404** means no rule (misconfiguration, not “unlimited”).

Fixed `application_name`: `co-todo`, `typing`, `tshirt-gallery`.

`route_name` is a **stable template**, not a real id (`/todos/:id`, `/api/shirts/:id`). Register and check must use the same string. Method is uppercase.

## Client behavior (all three apps)

`RATE_LIMITER_URL` is the origin only (`http://localhost:8080`).

On each protected request, after the real client IP is known:

1. `POST /limits/check` with a **300ms** timeout.
2. `allowed: false` → **429** `{ "error": "rate limit exceeded" }` and stop.
3. Timeout, network error, non-200, or **404** → **503** `{ "error": "rate limiter unavailable" }` (**fail closed**). No local fallback.
4. Do not limit liveness (`/health`, `/api/health`).

Seed every protected method+template once (script or documented curl). Map current local limits into `capacity` / `refill_rate` (max 100). Put that table in the child spec. Update `.env.example`, compose so the app can reach the limiter, and a short README note. Keep frontend handling if the status stays 429.

## Where to start

- **co-todo** — Gin. Replace `backend/internal/middleware/ratelimit.go` and the aggressive/moderate/soft hooks in `todo_controller.go` / `config.RateLimit`. Keep separate `route_name`s: writes vs single-todo/analytics vs list. Do not use one global bucket.
- **typing** — Phoenix API (`backend/`, port 4000), not Vite. Plug HTTP routes that create or mutate rooms/games. Do not call this HTTP API from the websocket frame loop.
- **tshirt-gallery** — Gin. Replace `backend/middleware/rate-limit.go`. Today only `POST /api/auth` is limited; also limit authenticated shirt writes (`POST/PUT/DELETE` on `/api/shirts…`). Leave public shirt GETs unlimited unless the child spec explains why.

## Worktrees and agent order

Private worktree per repo from `main`, separate directory (e.g. `../co-todo-ratelimit`). Branch: `feat/universal-rate-limiter`.

Order: (1) read this file; (2) write `docs/rate-limiter-spec.md` in that worktree only — route table, files, env, seed commands, how to test 200 / 429 / 503; (3) implement only from that child spec. No PRs, no extra agents.

Out of scope: limiter UI, new algorithms, frontend redesign, load-test rewrites beyond 429/503.

## Phase 2 (tshirt-gallery + typing only)

To rate-limit former public routes (`GET` catalog/auth, CORS `OPTIONS`, typing `GET /` / `GET /api/games/:code`, WebSocket **handshake** on `/socket`), see **`integration-phase2-public-routes-spec.md`**. Two agents, one repo each; each updates its child `docs/rate-limiter-spec.md`, implements, and commits on `feat/universal-rate-limiter`.
