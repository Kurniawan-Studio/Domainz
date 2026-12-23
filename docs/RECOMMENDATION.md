# Recommendation Engine — Architecture

The Rust engine in `backend/src/recommendation/` is a pure, deterministic
component. The main application owns HTTP, users, and storage; the engine
only turns **posts + a reader profile** into a **ranked, explained feed**.
It never reads or writes a database, which keeps it unit-testable and
portable (same code can later move behind a service boundary or into a
SaaS worker without changing the scoring rules).

## How the main application calls it

HTTP (today):

```http
GET  /api/feed?profile=student|researcher|cold&limit=10
POST /api/feed        { "profile": {...}, "posts": [...], "limit": 10, "now_ms": 123 }
GET  /api/books?profile=student&limit=10
POST /api/books       { "profile": {...}, "books": [...], "limit": 10 }
```

In-process (same API the handlers use):

```rust
let engine = RecommendationEngine::default(); // or ::new(RankingConfig { .. })
let ranked = engine.rank_posts(&profile, &candidate_posts, now_ms, 10)?;
for item in &ranked {
    println!("{} {:.2} {:?}", item.post.title, item.score, item.explanation.reasons);
}
```

Errors are `Result<_, RecoError>` (`InvalidConfig` / `InvalidSignal` /
`InvalidInput`) — the HTTP layer maps them to `422`. The engine never
panics on untrusted input; oversized posts/profiles are rejected by
`validate()`.

## Scoring rules (baseline: transparent weighted scoring)

Six signals, each normalized to `0..=1`, weights sum to 1
(`RankingConfig::default()`):

| Signal | Weight | Meaning |
|---|---|---|
| relevance | 0.25 | avg interest weight of matching topics (cold-start = neutral 0.5) |
| quality | 0.25 | completeness + clarity + usefulness |
| learning value | 0.20 | does it actually teach something |
| credibility | 0.15 | evidence, source transparency, corrections — scaled by source coverage |
| freshness | 0.10 | exponential decay, 30-day half-life, evergreen floor 0.35 for tutorials/books/articles with learning ≥ 0.6 |
| feedback | 0.05 | explicit saves / topic preferences (neutral 0.5 default) |

After the weighted sum:

- **Penalties** (spam, duplicate, engagement bait, misleading headline,
  unsupported claims) cut the score multiplicatively (`penalty_strength`
  0.6); spam ≥ 0.9 is excluded outright.
- **New creators** with quality ≥ 0.6 get a small bonus
  (`new_creator_bonus` 0.03 × quality) — fair exposure, not a free rank.
- **Diversity reranking**: a greedy pass discounts topics/authors already
  shown (`diversity_*_penalty` 0.08 each), so one author/topic cannot
  fill the feed.
- **Hidden / "not interested"** posts, authors, and topics are excluded
  before scoring.
- **Deterministic ties**: score → newer → smaller id. Same inputs +
  config ⇒ same output, regardless of input order. No randomness, no clock
  reads (`now_ms` is a parameter).
- **Popularity is not used.** `like_count`/`save_count` are carried for
  transparency only and never enter the score.

### Honesty about truth

Explanations report evidence signals ("2 verifiable sources attached",
"claims have no sources — check them yourself") and a
credibility *label* for those signals. The engine does **not** claim to
verify factual truth; uncertainty is stated, not hidden.

## Evaluation

`backend/src/recommendation/evaluation.rs` computes per-feed metrics
(avg relevance/quality/freshness, source coverage, topic diversity,
top-author share). `tests/recommendation_evaluation.rs` is the named
scenario baseline: relevant-quiet beats viral-shallow, old-evergreen
stays up, repeated author is diversified, new creator gets exposure,
unsupported claims are penalised + flagged, spam excluded, cold-start
works, determinism holds, and ranking 1,000 posts stays fast. Compare
future changes against these tests + metrics before merging.

## Data model

Postgres: `backend/migrations/0002_social_feed.sql` — `topics`, `sources`,
`posts` (+ signal columns, CHECK 0..1), `post_sources`, `books`,
`bookmarks`, `user_preferences`, `reading_progress`,
`recommendation_feedback`. Rust mirrors: `model.rs` (`UserProfile`, `Post`,
`Book`, `Bookmark`, `ReadingProgress`, `RecommendationFeedback`, …).
Existing editor tables from `0001` are untouched.

## Run & test

```bash
export PATH="/root/.cargo/bin:$PATH"
npm run backend:dev        # Rust API on 127.0.0.1:8787
npm run dev                # UI on 127.0.0.1:5173 → open ?view=feed
cargo test --test recommendation_evaluation
npm run verify             # full gate: TS check + tests + Rust check + tests
```

## Deliberately not yet

No ML (a measurable weighted baseline comes first), no cross-device sync
of saves/hides (localStorage today; `0002` tables are ready), no auth
(users are `TEXT` subjects until login exists). Vercel functions:
`api/feed.rs`, `api/books.rs` next to the existing `api/health.rs`.
