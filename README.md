# Agora

A questions and answers web service, built with axum, tokio, serde, sqlx and Postgres.

[![Continuous Integration](https://github.com/vamshidhardugga/agora/actions/workflows/ci.yml/badge.svg)](https://github.com/vamshidhardugga/agora/actions/workflows/ci.yml)

## Run

The service runs in Docker and takes all its settings from environment variables. It does not start if one is missing or empty.

`docker compose` reads them from your shell or from a `.env` file. Create the file:

```sh
cp .env.example .env
docker compose up --build
```

The service migrates the database when it starts.

## API

| Method | Path                      | Token | Details                                                         |
| ------ | ------------------------- | ----- | --------------------------------------------------------------- |
| GET    | `/health`                 |       | Is the service running?                                         |
| GET    | `/ready`                  |       | Does the database answer?                                       |
| POST   | `/registration`           |       | JSON: `email`, `password` (at least 8 characters)               |
| POST   | `/login`                  |       | JSON: `email`, `password`                                       |
| GET    | `/questions`              |       | Optional query: `limit` (at most 100, the default) and `offset` |
| POST   | `/questions`              | yes   | JSON: `title`, `content`, optional `tags`                       |
| PUT    | `/questions/{id}`         | owner | JSON: `title`, `content`, optional `tags`                       |
| DELETE | `/questions/{id}`         | owner |                                                                 |
| GET    | `/questions/{id}/answers` |       | Optional query: `limit` (at most 100, the default) and `offset` |
| POST   | `/answers`                | yes   | JSON: `question_id`, `content`                                  |

`/login` returns a token that is valid for one day. Send it in the `Authorization` header.

Creating something returns 201, and deleting returns 204 without a body. Errors have a JSON body such as `{"error": "Question not found"}`.

A client can send 10 requests to `/registration` and `/login` at once, and then 10 per minute. After that it gets a 429 with a `Retry-After` header. Clients are told apart by the IP address of the connection, so behind a reverse proxy they all share one limit. In that case, limit the requests in the proxy.

## Test

The tests need the database. They create their own databases on it.

```sh
docker compose up -d database
DATABASE_URL=postgres://agora:agora@localhost:5432/agora cargo test
```

The SQL is checked when the service is compiled, against the query data in `.sqlx`. After changing a query or a migration, update the data with [sqlx-cli](https://crates.io/crates/sqlx-cli):

```sh
export DATABASE_URL=postgres://agora:agora@localhost:5432/agora
sqlx migrate run
cargo sqlx prepare
```

`.cargo/config.toml` builds for Linux by default. On another system, add your own target, such as `--target x86_64-apple-darwin`.
