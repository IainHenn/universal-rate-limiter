# universal-rate-limiter

Central rate-limiter service that other projects can call so rate limiting doesn't get rebuilt for every app. It's best used if you clone onto your server, and then have your other services call it. It's also strongest if your other projects are in the same language (so you can create a small SDK/wrapper over the API). 

## Stack

- Rust + Tokio
- Axum (HTTP router)
- SQLx + PostgreSQL
- Redis (config + per-client token buckets)
- Docker Compose

## Project layout

```
src/
  main.rs                 # bootstrap
  config.rs               # env config
  db.rs                   # pool + migrations
  router.rs               # route registration
  state.rs                # shared app state
  error.rs                # API error type
  controllers/            # HTTP handlers
  services/               # business logic
  repositories/           # DB access
  models/                 # domain types
migrations/               # SQLx migrations
```

## API

| Method | Path | Purpose |
|--------|------|---------|
| `GET` | `/health` | Liveness; includes DB probe |
| `POST` | `/limits/check` | Evaluate rate limit for a client + route (body: `LimitInput`) |
| `GET` | `/limits?limit=&offset=` | List limit configs (paginated) |
| `POST` | `/limits` | Register a limit rule and warm cache (`AddLimitInput`) |
| `GET` | `/limits/{id}` | Get one config by UUID |
| `PATCH` | `/limits/{id}` | Partial update (`UpdateLimitInput`) |
| `DELETE` | `/limits/{id}` | Remove config and cache entry |

Example (after Postgres and Redis are running):

```bash
curl http://localhost:8080/health

curl -X POST http://localhost:8080/limits/check \
  -H "Content-Type: application/json" \
  -d '{"ip":"203.0.113.1","application_name":"my-api","route_name":"/v1/foo","method_name":"GET"}'

curl "http://localhost:8080/limits?limit=10&offset=0"
```

## Local development

1. Copy the env file:

```bash
cp .env.example .env
```

2. Start Postgres and Redis (Compose maps **5000→5432** for DB and **6380→6379** for Redis on the host):

```bash
docker compose up -d db redis
```

3. Run the API (loads `.env` via `dotenvy`):

```bash
cargo run
```

4. Health check:

```bash
curl http://localhost:8080/health
```

Use the host URLs in `.env.example` (`DATABASE_URL` on port **5000**, `REDIS_URL` on **6380**). If another Redis already listens on **6379**, prefer **6380** so the API and `docker compose redis` are the same instance.

## Full stack with Docker

```bash
docker compose up --build
```

| Service | Host URL |
|---------|----------|
| API | `http://localhost:8080` |
| Postgres | `localhost:5000` (user `rate_limiter`, password `rate_limiter`, DB `rate_limiter`) |
| Redis | `localhost:6380` |

Inside the Compose network the `api` service uses `redis://redis:6379/` and `postgres://…@db:5432/…`.

## Environment

| Variable | Default | Description |
|----------|---------|-------------|
| `DATABASE_URL` | required | Postgres connection URL |
| `REDIS_URL` | `redis://127.0.0.1:6379/` | Redis for limit config and buckets |
| `PORT` | `8080` | HTTP listen port |
| `RUST_LOG` | — | tracing filter (e.g. `universal_rate_limiter=debug,tower_http=debug`) |

Recommended local values with this repo’s Compose file are in [`.env.example`](.env.example). 