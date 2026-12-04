# Phase 2 master spec: rate-limit remaining public HTTP + WebSocket handshake

**Audience:** Two agents — one for **tshirt-gallery**, one for **typing**. Do not touch `co-todo` or the other app’s repo.

**Parent specs:** `integration-master-spec.md` (contract + client behavior) and each repo’s existing `docs/rate-limiter-spec.md` on branch `feat/universal-rate-limiter`.

**Goal:** Extend integration so routes that were intentionally public in phase 1 are now protected via the same universal limiter (`POST /limits/check`, 300ms timeout, **429** when denied, **503** fail-closed). Phase 1 commits stay; this is additive work on the same feature branch unless you need a short-lived sub-branch — then merge back to `feat/universal-rate-limiter`.

**Health stays unlimited:** `GET /api/health` only (and `co-todo` `/health` is unchanged and out of scope).

---

## Shared prerequisite: `OPTIONS` on the limiter

The limiter’s `http_method` enum currently has `GET|POST|PUT|PATCH|DELETE` only. Both apps must register and check **`OPTIONS`**.

**Who:** Whichever agent needs it first (or both coordinate once). Work in `universal-rate-limiter` on a small commit, then both apps depend on that API:

1. Add `OPTIONS` to Rust `HttpMethods` in `src/models/limits.rs`.
2. Postgres: migration `ALTER TYPE http_method ADD VALUE IF NOT EXISTS 'OPTIONS';` (or equivalent in this repo’s migration style).
3. Confirm `POST /limits` and `POST /limits/check` accept `"method_name":"OPTIONS"`.
4. README one-line note if the allowed methods list is documented.

Do **not** change bucket algorithms or unrelated limiter code.

**Stable key for CORS preflight (both apps):** use one bucket per application, not per path:

| `route_name` | `method_name` | Suggested `capacity` | Suggested `refill_rate` |
|--------------|---------------|----------------------|---------------------------|
| `*` | `OPTIONS` | 100 | 20 |

Rationale: browsers send many preflights; one global OPTIONS bucket avoids 404/misconfiguration from missing per-path rules. **Order matters in app code:** run the limiter check **before** answering OPTIONS with `204` and CORS headers, or preflight will bypass the limiter.

---

## Agent workflow (each app)

1. Read this file and `integration-master-spec.md`.
2. Open the private worktree (below), branch `feat/universal-rate-limiter`.
3. **Rewrite** that repo’s `docs/rate-limiter-spec.md`: merge phase 1 table with the new rows below; adjust `capacity` / `refill_rate` if you document a better tier; keep seed + test sections accurate.
4. Implement, update `scripts/seed-rate-limits.sh`, tests, README if needed.
5. **Commit** on `feat/universal-rate-limiter` (message explains phase 2 public routes / socket). No PR unless the user asks later.

**Worktrees (examples):**

| App | Worktree | `application_name` |
|-----|----------|-------------------|
| tshirt-gallery | `C:\Users\Iaine\.vscode\tshirt-gallery-ratelimit` | `tshirt-gallery` |
| typing | `C:\Users\Iaine\.vscode\typing-ratelimit` | `typing` |

**Limiter local:** API `http://localhost:8080`, Postgres `5000`, Redis `6380`. Windows typing: prefer `RATE_LIMITER_URL=http://127.0.0.1:8080`.

---

## tshirt-gallery agent

### New protected routes (in addition to phase 1)

| `route_name` | `method_name` | Suggested `capacity` | Suggested `refill_rate` | Notes |
|--------------|---------------|----------------------|---------------------------|--------|
| `/api/shirts` | `GET` | 60 | 30 | Public catalog list |
| `/api/shirts/:id` | `GET` | 30 | 10 | Public detail |
| `/api/auth` | `GET` | 20 | 5 | Session probe |
| `*` | `OPTIONS` | 100 | 20 | All CORS preflight (see prerequisite) |

Phase 1 routes (`POST /api/auth`, shirt mutations) unchanged — same templates and limits.

### Implementation hints

- Today `main.go` registers public `GET`s **outside** `CheckRateLimit()`; move them behind rate limiting **without** `RequireAuth()`.
- `middleware/rate-limit.go` skips `OPTIONS` — remove that skip for the shared OPTIONS bucket, or call a shared helper from `middleware/cors.go` **before** `AbortWithStatus(204)`.
- `route_name` for Gin routes must be `c.FullPath()` templates (e.g. `/api/shirts/:id`).
- For OPTIONS handled only in CORS (no Gin route), pass explicit `route_name: "*"` and `method_name: OPTIONS` to the check client.
- Extend middleware tests for GET routes and OPTIONS behavior (mock limiter or stub transport as in phase 1).
- Update `scripts/seed-rate-limits.sh` to register all routes (phase 1 + phase 2).

### Tests to document in child spec

- `GET /api/shirts` → 200 when allowed; burst → 429.
- OPTIONS with `Origin` + `Access-Control-Request-Method` → 204 when allowed; burst → 429 (and no CORS success body on deny).
- Limiter down → 503 on protected routes; `GET /api/health` still 200.

---

## typing agent

### New protected routes (in addition to phase 1)

| `route_name` | `method_name` | Suggested `capacity` | Suggested `refill_rate` | Notes |
|--------------|---------------|----------------------|---------------------------|--------|
| `/api/games/:code` | `GET` | 30 | 10 | Join / poll room metadata |
| `/` | `GET` | 30 | 10 | API index JSON |
| `*` | `OPTIONS` | 100 | 20 | `options "/*path"` + `CORSPlug` (check before 204) |
| `/socket` | `GET` | 20 | 5 | **WebSocket handshake only** (see below) |

Phase 1 `POST /api/games` unchanged.

### WebSocket (`/socket`)

- **Do not** call the limiter on every channel message or game event.
- **Do** call the limiter once per successful **connection** in `TypingWeb.UserSocket.connect/3` (upgrade is HTTP **GET**).
- Use `route_name` `/socket` and `method_name` `GET` for register and check.
- Enable peer IP on the socket, e.g. `connect_info: [:peer_data, :x_forwarded_for]` on `socket "/socket", ...` in `endpoint.ex`, and derive the same client IP style as the plug (`remote_ip` / forwarded header policy — document in child spec).
- **Denied or limiter error:** reject the connection (`:error` or `{:error, ...}` per Phoenix docs). Document fail-closed semantics (no silent unlimited websocket when limiter is down).
- Add tests around `UserSocket` connect (mock `Typing.RateLimiter` or Bypass) for allow / deny / unavailable.

### OPTIONS + CORS

- `TypingWeb.CORSPlug` and `options "/*path"` short-circuit before other plugs — insert rate limiting **before** the 204 response (dedicated plug in the `options` route pipeline, or shared function called from `CORSPlug` with explicit `*, OPTIONS`).

### Router / plug

- Extend `rate_limited` pipeline or add plugs with explicit `route_name` / `method_name` (phase 1 pattern — pipeline plugs do not get `phoenix_route` automatically).
- Apply to `GET /`, `GET /api/games/:code`, and OPTIONS path.

### Seed + tests

- Update `scripts/seed-rate-limits.sh` for all routes (phase 1 + phase 2).
- Document: GET game 200/429, OPTIONS 204/429, websocket connect allowed/denied, health still unlimited.

---

## Out of scope

- Frontend changes except handling existing 429/503 if new routes surface them.
- Rate-limiting `/socket` channel messages, Phoenix LiveView, or static asset requests.
- co-todo changes.
- Limiter UI or non-`OPTIONS` limiter refactors.

---

## Definition of done (each agent)

- [ ] Limiter accepts `OPTIONS` (shared prerequisite committed if you own it).
- [ ] `docs/rate-limiter-spec.md` updated in your worktree only.
- [ ] Code + seed script + tests.
- [ ] Git commit on `feat/universal-rate-limiter` with a clear message.
- [ ] Child spec lists exact curl or mix test commands for 200 / 429 / 503 on at least one new route plus health unchanged.