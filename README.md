# CommunityKit

A full-stack community platform built with Next.js, Rust (Axum), PostgreSQL,
and Clerk authentication — deployed on Zerops.

## Stack

| Layer | Technology |
|---|---|
| Frontend | Next.js 15.3 (App Router, TypeScript) |
| Authentication | Clerk v6 (`@clerk/nextjs`) |
| Backend API | Rust — Axum 0.7, Tokio |
| JWT verification | `jsonwebtoken` crate (RS256 + JWKS) |
| Database client | `sqlx` 0.8 (async, compile-safe) |
| Database | PostgreSQL 18 |
| Platform | Zerops |

## Architecture

```
Browser → Next.js (web, :3000) → Axum API (api, :8080) → PostgreSQL (db, :5432)
```

- The **frontend** handles Clerk sign-in/sign-up UI and forwards session tokens
  to the API as `Authorization: Bearer <token>` headers from Server Components.
- The **API** verifies tokens against Clerk's JWKS endpoint (RS256), extracts
  the `sub` claim as `clerk_user_id`, upserts the user in PostgreSQL, and
  returns the persisted record.
- **PostgreSQL** stores one row per unique Clerk user with a UUID primary key
  and `created_at` / `updated_at` timestamps.

See [docs/architecture.md](docs/architecture.md) for the full flow diagram.

## Project Structure

```
communitykit/
├── web/                    Next.js frontend
│   ├── src/
│   │   ├── app/
│   │   │   ├── layout.tsx          ClerkProvider wrapper
│   │   │   ├── page.tsx            Public home page
│   │   │   ├── dashboard/
│   │   │   │   └── page.tsx        Protected dashboard — calls /api/me
│   │   │   ├── sign-in/[[...sign-in]]/page.tsx
│   │   │   └── sign-up/[[...sign-up]]/page.tsx
│   │   └── middleware.ts           clerkMiddleware()
│   ├── zerops.yaml
│   └── package.json
│
├── api/                    Rust Axum backend
│   ├── src/
│   │   └── main.rs         Routes, JWT verification, DB upsert
│   ├── migrations/
│   │   └── 0001_create_users.sql
│   ├── zerops.yaml
│   └── Cargo.toml
│
├── docs/
│   └── architecture.md
├── .env.example
├── .gitignore
└── README.md
```

## Auth Flow

1. User visits `/dashboard` — unauthenticated → redirect to `/sign-in`
2. Clerk renders sign-in UI
3. On success, Clerk issues a signed RS256 JWT
4. Next.js Server Component calls `getToken()` and forwards it to the API
5. Axum extracts `Authorization: Bearer <token>`, fetches JWKS from Clerk,
   verifies the RS256 signature, and extracts `sub` (the Clerk user ID)
6. Axum upserts the user in PostgreSQL
7. Dashboard displays `id`, `clerk_user_id`, `created_at`, `updated_at`

## Clerk JWT Verification (Rust)

The API fetches Clerk's JWKS on startup and caches the `DecodingKey` objects
in `AppState`. On every request to `/api/me`:

```rust
let mut validation = Validation::new(Algorithm::RS256);
validation.validate_aud = false;
let data = decode::<Claims>(token, &key, &validation)?;
let clerk_user_id = data.claims.sub;
```

No secret key is used — verification is done with Clerk's public RSA keys only.

## PostgreSQL Schema

```sql
CREATE TABLE users (
    id           UUID        PRIMARY KEY DEFAULT gen_random_uuid(),
    clerk_user_id TEXT        UNIQUE NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
```

Migrations run automatically on API startup via `sqlx::migrate!("./migrations")`.

## API Endpoints

| Method | Path | Auth | Response |
|---|---|---|---|
| GET | `/health` | public | `{"status":"ok"}` |
| GET | `/api/public` | public | `{"message":"Public API works"}` |
| GET | `/api/me` | Bearer JWT | `{"authenticated":true,"user":{...}}` |

### `/api/me` response

```json
{
  "authenticated": true,
  "user": {
    "id": "550e8400-e29b-41d4-a716-446655440000",
    "clerk_user_id": "user_2abc...",
    "created_at": "2026-05-08T12:00:00Z",
    "updated_at": "2026-05-08T12:05:00Z"
  }
}
```

Errors: `401 {"error":"missing token"}` or `401 {"error":"invalid token"}`

## Environment Variables

Copy `.env.example` to `.env.local` (frontend) and fill in real values.
Never commit `.env` files.

### Frontend (`web/`)

| Variable | Description |
|---|---|
| `NEXT_PUBLIC_API_URL` | Public URL of the Rust API |
| `NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` | Clerk publishable key (safe to expose) |
| `CLERK_SECRET_KEY` | Clerk secret key (server-side only) |
| `NEXT_PUBLIC_CLERK_SIGN_IN_URL` | `/sign-in` |
| `NEXT_PUBLIC_CLERK_SIGN_UP_URL` | `/sign-up` |
| `NEXT_PUBLIC_CLERK_AFTER_SIGN_IN_URL` | `/dashboard` |
| `NEXT_PUBLIC_CLERK_AFTER_SIGN_UP_URL` | `/dashboard` |
| `NODE_OPTIONS` | `--max-old-space-size=1024` |

### Backend (`api/`)

| Variable | Description |
|---|---|
| `CLERK_JWKS_URL` | `https://<instance>.clerk.accounts.dev/.well-known/jwks.json` |
| `DATABASE_URL` | `postgresql://user:pass@host:5432/dbname` |

## Local Development

### Prerequisites

- Node.js 22+
- Rust (stable toolchain)
- PostgreSQL 14+
- A Clerk account (free tier is fine)

### Frontend

```bash
cd web
cp ../.env.example .env.local   # fill in your Clerk keys and API URL
npm install
npm run dev                      # http://localhost:3000
```

### Backend

```bash
cd api
export DATABASE_URL=postgresql://postgres:password@localhost:5432/communitykit
export CLERK_JWKS_URL=https://YOUR_INSTANCE.clerk.accounts.dev/.well-known/jwks.json

# Create the database
psql -c "CREATE DATABASE communitykit;"

# Run (migrations apply automatically on startup)
cargo run
# Listening on 0.0.0.0:8080
```

## Zerops Deployment

Each service has its own `zerops.yaml`. Services run in dev mode
(`start: zsc noop --silent`) — the process is started via `zerops_dev_server`
or ZCP after each deploy.

### API env vars on Zerops

`DATABASE_URL` is wired automatically in `api/zerops.yaml` via cross-service
references:

```yaml
envVariables:
  DATABASE_URL: postgresql://${db_user}:${db_password}@db:${db_port}/${db_dbName}
```

`CLERK_JWKS_URL` is set once via the Zerops dashboard or CLI as a service-level
env var.

### Web env vars on Zerops

`NEXT_PUBLIC_API_URL` and the routing URLs are set in `web/zerops.yaml`.
`NEXT_PUBLIC_CLERK_PUBLISHABLE_KEY` and `CLERK_SECRET_KEY` are set via the
Zerops dashboard.

## Roadmap — v0.2

- [ ] Add a `communities` table (id, name, slug, created_by)
- [ ] Add a `members` table (user_id, community_id, role, joined_at)
- [ ] Add a `posts` table (id, community_id, author_id, body, created_at)
- [ ] REST endpoints: create community, join community, create post, list posts
- [ ] Update dashboard to list joined communities and recent posts
- [ ] Add role-based access control (admin / member)
- [ ] Add pagination to list endpoints
- [ ] Add rate limiting middleware to the Axum API
