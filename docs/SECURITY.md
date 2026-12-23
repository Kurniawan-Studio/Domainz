# Security & Audit Notes

Threat model in one paragraph: DomainZ is a read-mostly learning app.
The Rust API serves a demo catalog and ranks caller-supplied posts;
the frontend renders everything through `textContent` and stored
values are sanitized before use. There is no auth yet, so the main
risks are script injection, abusive input sizes, external-link
schemes, and leaking credentials — the controls below target those.

## Controls in place

- **Input validation (Rust):** every post/book/profile is validated
  before scoring — signal ranges, size caps (title/body/topics/sources),
  topic length, and source URLs restricted to whitespace-free
  `http(s)://` links. Invalid input returns `422`, never panics
  (extreme timestamps use saturating arithmetic).
- **Request hardening (Rust/Axum):** 64 KB body limit, 10 s timeout,
  per-client rate limiting, security headers (nosniff, DENY framing,
  no-referrer, CSP `default-src 'none'` on the API).
- **Database health probe** is time-bounded (3 s) so an unreachable
  Neon instance answers `unavailable` fast instead of hanging.
- **Frontend:** all API/book text goes through `textContent`;
  external links are only rendered for `https://` URLs; corrupted
  localStorage values (progress/saved lists) are sanitized to finite
  numbers/strings on read.
- **VIP CSP (Vercel):** `script-src 'self'` (no inline scripts — the
  build emits only external modules), `default-src 'self'`,
  `object-src 'none'`, frame restrictions.
- **Book mirroring integrity:** `scripts/fetch-free-books.mjs` only
  mirrors public-domain Project Gutenberg texts, rejects downloads
  whose internal Gutenberg ebook number does not match the requested
  ID, caps sizes, and never fails the build on a network error.
- **Catalog verification:** every Gutenberg entry's ID + title were
  checked against its live catalog page before being added; two
  wrong-ID entries found by audit were corrected (Art of War, Emerson).
- **Secrets:** credentials live only in env vars (`DATABASE_URL`,
  optional AI keys). `.env*` is git-ignored, no token is stored in a
  git remote URL, and public config endpoints expose only booleans.

## Known limitations (accepted, documented)

- No user accounts yet: saved books/posts and reading progress live
  in `localStorage` on one device. The `bookmarks` table exists for
  when auth lands.
- Rate limiting keys on proxy-provided client IP headers; direct
  connections without them share one bucket (fail-closed-ish).
- Mirrored texts are fetched at build time; a Gutenberg outage at
  deploy time means affected books fall back to publisher links
  (the build still succeeds).
- OpenStax/Caltech/publisher books are linked, not mirrored, unless
  their license clearly permits redistribution.

## Audit history

- Dec 2026: full audit — overflow-safe timestamps, duplicate-ID
  dedupe, URL scheme/control-char validation, bounded DB probe,
  non-finite-sort hardening, reader path encoding, mirror integrity
  check, CSP script tightening, git-remote token scrub. All covered
  by regression tests in `tests/recommendation_evaluation.rs` and
  `tests/feed-page.test.ts`.
