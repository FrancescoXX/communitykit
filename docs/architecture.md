# CommunityKit — Architecture

## Overview

CommunityKit is a full-stack web application with a clear separation between
frontend, backend API, and database. All three services run independently on
Zerops and communicate over the platform's internal network.

```
Browser
  │
  ▼
Next.js (web)          — nodejs@22, port 3000
  │  Clerk JS SDK      — handles sign-in/sign-up UI, token storage
  │  Server Components — fetch /api/public and /api/me server-side
  │
  │  Authorization: Bearer <clerk-session-token>
  ▼
Axum API (api)         — rust@stable, port 8080
  │  JWKS fetch        — pulls RS256 public keys from Clerk on startup
  │  JWT verification  — validates token signature and claims
  │  sqlx + PgPool     — async PostgreSQL connection pool
  │
  ▼
PostgreSQL (db)        — postgresql@18, port 5432
  │  users table       — persists clerk_user_id with UUID pk and timestamps
```

## Services

### web — Next.js 15 (App Router)

- TypeScript, React Server Components
- Clerk v6 for authentication (`@clerk/nextjs`)
- `clerkMiddleware()` runs on every request to maintain session state
- `/dashboard` is a Server Component that calls `auth()` and redirects
  unauthenticated users to `/sign-in` at the page level
- Clerk tokens are fetched server-side via `getToken()` and forwarded to
  the API as `Authorization: Bearer <token>` — the browser never touches
  the API directly

### api — Axum 0.7 (Rust)

- Async Rust HTTP server on Tokio
- Routes:
  - `GET /health` — public liveness check
  - `GET /api/public` — public demo endpoint
  - `GET /api/me` — protected: verifies JWT, upserts user, returns record
- JWT verification uses `jsonwebtoken` crate with RS256 algorithm
- JWKS keys are fetched from Clerk at startup and cached in `AppState`
- `reqwest` with `rustls-tls` for HTTP (no OpenSSL dependency)
- `sqlx` with `runtime-tokio-rustls` for async PostgreSQL queries
- SQL migrations run automatically on startup via `sqlx::migrate!()`

### db — PostgreSQL 18

- Managed by Zerops (NON_HA by default)
- Schema managed by the API via embedded sqlx migrations
- Connection string injected into the API at deploy time via zerops.yaml
  cross-service env var references

## Authentication Flow

```
1. User visits /dashboard (unauthenticated)
2. Next.js Server Component calls auth() → no userId → redirect /sign-in
3. Clerk renders sign-in UI (hosted components)
4. User signs in → Clerk issues a signed RS256 JWT (session token)
5. User is redirected to /dashboard
6. Server Component calls getToken() → receives JWT string
7. Server Component fetches GET /api/me with Authorization: Bearer <jwt>
8. Axum extracts Bearer token from Authorization header
9. Axum decodes JWT using cached JWKS keys → extracts sub (clerk_user_id)
10. Axum upserts user in PostgreSQL (INSERT ... ON CONFLICT DO UPDATE)
11. Axum returns { authenticated: true, user: { id, clerk_user_id, ... } }
12. Dashboard renders user record from API response
```

## Zerops Platform Integration

- Each service has its own `zerops.yaml` defining build and run config
- Services are in dev mode: `start: zsc noop --silent` keeps the container
  idle; the dev process is started manually via the Zerops CLI or ZCP
- Database credentials are wired via cross-service references in zerops.yaml:
  `DATABASE_URL: postgresql://${db_user}:${db_password}@db:${db_port}/${db_dbName}`
- Clerk env vars are set as service-level env vars via the Zerops dashboard
- Internal service-to-service communication uses hostnames directly (e.g. `db`)
- Public access is via Zerops subdomains (L7 load balancer → HTTPS)

## Security Notes

- JWTs are verified server-side (in Rust) using JWKS — the browser never
  sends credentials to an unverified endpoint
- `validate_aud = false` is set because Clerk's default audience claim is
  not required for backend-to-backend verification; enable it if you add
  audience restrictions in the Clerk dashboard
- `DATABASE_URL` is never in source code — always injected at runtime
- `CLERK_SECRET_KEY` is used only by the Next.js SDK for server-side
  Clerk API calls; it is never exposed to the browser
