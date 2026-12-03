# universal-rate-limiter

Central rate-limiter service that other projects can call so rate limiting doesn't get rebuilt for every app. It's best used if you clone onto your server, and then have your other services call it. It's also strongest if your other projects are in the same language (so you can create a small SDK/wrapper over the API). 

## Stack

- Rust + Tokio
- Axum (HTTP router)
- SQLx + PostgreSQL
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

## Local development

1. Copy env file (already present as `.env` for local use):

```bash
cp .env.example .env
```

2. Start Postgres:

```bash
docker compose up -d db
```

3. Run the API:

```bash
cargo run
```

4. Health check:

```bash
curl http://localhost:8080/health
```

## Full stack with Docker

```bash
docker compose up --build
```

API: `http://localhost:8080`  
Postgres: `localhost:5432` (`rate_limiter` / `rate_limiter`)

## Environment

| Variable       | Default | Description              |
|----------------|---------|--------------------------|
| `DATABASE_URL` | required | Postgres connection URL (`localhost:5000` when using Compose `db`; see `.env.example`) |
| `REDIS_URL`    | `redis://127.0.0.1:6379/` | Redis for limit config cache |
| `PORT`         | `8080`  | HTTP listen port         |
| `RUST_LOG`     | —       | tracing filter           |
