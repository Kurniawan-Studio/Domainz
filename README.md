# DomainZ — Learn with a Feed & Books

A learning app for students: useful material matched to your level and
interests, ranked by how much it teaches — not by likes.

## Experience

- **Feed** — useful posts at your level (Beginner / Student / Advanced),
  each with sources and an explanation of *why* it was recommended.
  Unsupported claims and engagement bait are flagged or pushed down.
- **Books** — real books that are free from their publishers:
  OpenStax textbooks (Rice University), *The Feynman Lectures on
  Physics* (Caltech), and public-domain classics from Project Gutenberg.

The code editor from the earlier Domain project was removed entirely:
DomainZ is for learning, not coding.

## Recommendation engine (Rust)

`backend/src/recommendation/` is a pure, deterministic, independently
testable component. Six normalized signals (relevance, quality,
freshness with an evergreen floor, learning value, credibility,
explicit feedback) are combined with explicit weights, then spam/bait
penalties and a greedy diversity pass (no single author/topic fills the
feed; new creators get a fair chance). Popularity never counts as
quality. See [`docs/RECOMMENDATION.md`](./docs/RECOMMENDATION.md).

API boundary:

```http
GET  /api/feed?profile=student|researcher|cold&limit=10
POST /api/feed        { "profile": {...}, "posts": [...], "limit": 10 }
GET  /api/books?profile=student&limit=10
```

## Stack

- Frontend: Vite + TypeScript (no runtime dependencies), `textContent`-only rendering
- Backend: Rust 2024, Axum, Vercel Rust functions (`api/*.rs`)
- Database: Neon Postgres via `sqlx` (`DATABASE_URL` env var)
  - Schema: `backend/migrations/0001_initial.sql` + `0002_social_feed.sql`

## Local development

```bash
npm install
npm run backend:dev   # Rust API on 127.0.0.1:8787
npm run dev           # UI on 127.0.0.1:5173 (Vite proxies /api/*)
```

Copy `.env.example` to `.env` for local credentials. Never commit secrets.

## Verification

```bash
export PATH="/root/.cargo/bin:$PATH"
npm run verify   # tsc + vitest + cargo check + cargo test
```

## Deployment

GitHub-connected Vercel deployments: push to `main` → Vercel builds and
deploys automatically. Set `DATABASE_URL` (Neon pooled connection
string) in the Vercel project's Environment Variables.
