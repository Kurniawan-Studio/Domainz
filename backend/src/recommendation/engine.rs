//! The ranking engine: pure functions over [`Post`] / [`Book`] values.
//!
//! Design rules, in order:
//!
//! 1. **Explainable weighted scoring.** Six normalized signals
//!    (relevance, quality, freshness, learning value, credibility,
//!    feedback) are combined with explicit weights from
//!    [`RankingConfig`]. No signal can dominate: each is clamped to
//!    `0.0..=1.0` before weighting, and the weights sum to 1.
//! 2. **Popularity is not quality.** `like_count` / `save_count` never
//!    enter the score. A viral post with little learning value ranks
//!    below a quiet post that teaches something well.
//! 3. **Penalties, not vibes.** Spam, duplicates, engagement bait,
//!    misleading headlines, and unsupported claims cut the score
//!    multiplicatively; severe spam is excluded outright.
//! 4. **Diversity reranking.** After scoring, a greedy pass picks items
//!    one at a time, discounting topics/authors already shown, so the
//!    feed does not become one author's monologue or one topic's echo.
//! 5. **Deterministic.** Identical inputs + config always produce the
//!    identical order: ties break by published date (newer first),
//!    then by id (ascending). No randomness anywhere.
//! 6. **Honest uncertainty.** Explanations report *evidence signals*
//!    (sources present, corrections handled, ...). They never claim
//!    the engine has verified a claim is true.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use super::{
    RankingConfig, RecoError,
    model::{Book, ContentType, Post, QualitySignals, UserProfile},
};

const MS_PER_DAY: i64 = 86_400_000;

/// Every normalized signal that fed one score, exposed so the app can
/// show *why* an item ranked where it did and so future changes can be
/// compared against this baseline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SignalBreakdown {
    pub relevance: f64,
    pub quality: f64,
    pub freshness: f64,
    pub learning_value: f64,
    pub credibility: f64,
    pub feedback: f64,
    /// Combined penalty in `0.0..=1.0` before `penalty_strength`.
    pub penalty: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Explanation {
    pub reasons: Vec<String>,
    pub cautions: Vec<String>,
    /// `"low" | "medium" | "high"` — a label for the *evidence signals*,
    /// explicitly not a verdict that a claim is true or false.
    pub credibility_label: String,
    pub cold_start: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RankedPost {
    pub post: Post,
    /// Score before diversity reranking, in `0.0..=1.0`.
    pub score: f64,
    /// Score used by the greedy diversity pass (score minus repeats).
    pub adjusted_score: f64,
    pub signals: SignalBreakdown,
    pub explanation: Explanation,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RankedBook {
    pub book: Book,
    pub score: f64,
    pub signals: SignalBreakdown,
    pub explanation: Explanation,
}

fn clamp01(v: f64) -> f64 {
    if v.is_nan() { 0.0 } else { v.clamp(0.0, 1.0) }
}

/// Relevance = average interest weight of the post's matching topics.
/// Cold-start readers (no preferences yet) get a neutral 0.5 so that
/// quality/learning carry the first impressions instead of guessing.
fn relevance(profile: &UserProfile, topics: &[String]) -> (f64, Vec<String>) {
    if profile.topic_weights.is_empty() {
        return (0.5, Vec::new());
    }
    let mut matched: Vec<(&String, f64)> = topics
        .iter()
        .filter_map(|t| profile.topic_weights.get(t).map(|w| (t, *w)))
        .collect();
    if matched.is_empty() {
        return (0.05, Vec::new());
    }
    matched.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.0.cmp(b.0))
    });
    let avg = matched.iter().map(|(_, w)| *w).sum::<f64>() / matched.len() as f64;
    (
        clamp01(avg),
        matched.iter().map(|(t, _)| (*t).clone()).collect(),
    )
}

fn quality_of(q: &QualitySignals) -> f64 {
    clamp01((q.completeness + q.clarity + q.usefulness) / 3.0)
}

/// Credibility from evidence signals only. Source coverage scales the
/// evidence average: claims with no sources can never look credible,
/// no matter how confident the prose sounds.
fn credibility_of(q: &QualitySignals, source_count: usize) -> f64 {
    let evidence = (q.evidence_quality + q.source_transparency + q.corrections_handled) / 3.0;
    let coverage = (source_count.min(2) as f64) / 2.0;
    clamp01(evidence * (0.6 + 0.4 * coverage))
}

/// Exponential freshness decay with an evergreen floor: a tutorial with
/// real learning value never decays below `evergreen_floor`, so old but
/// valuable knowledge stays findable while news still fades fast.
fn freshness_of(
    config: &RankingConfig,
    published_at_ms: i64,
    now_ms: i64,
    content_type: ContentType,
    learning_value: f64,
) -> f64 {
    // saturating_sub: published_at_ms is untrusted input — an extreme
    // value must decay to "very old", never overflow/panic the engine.
    let age_days = (now_ms.saturating_sub(published_at_ms).max(0) as f64) / MS_PER_DAY as f64;
    let raw = 0.5_f64.powf(age_days / config.freshness_half_life_days);
    if content_type.is_evergreen() && learning_value >= 0.6 {
        raw.max(config.evergreen_floor)
    } else {
        clamp01(raw)
    }
}

fn penalty_of(p: &super::model::PenaltySignals) -> f64 {
    clamp01(
        p.spam * 0.5
            + p.duplicate * 0.4
            + p.engagement_bait * 0.4
            + p.misleading_headline * 0.4
            + p.unsupported_claims * 0.3,
    )
}

/// Explicit feedback signal: saved authors/topics lean positive, but a
/// neutral 0.5 default keeps new readers (and new topics) in play.
fn feedback_of(profile: &UserProfile, post: &Post) -> f64 {
    let mut signal = 0.5;
    if profile.saved_post_ids.iter().any(|id| id == &post.id) {
        signal = 0.9;
    } else if post
        .topics
        .iter()
        .any(|t| profile.not_interested_topics.contains(t))
    {
        signal = 0.1;
    }
    signal
}

/// Everything needed to score one item, bundled so `score_parts`
/// stays readable as signals grow.
struct ScoreInput<'a> {
    profile: &'a UserProfile,
    topics: &'a [String],
    content_type: ContentType,
    published_at_ms: i64,
    source_count: usize,
    quality: &'a QualitySignals,
    penalties: &'a super::model::PenaltySignals,
    feedback: f64,
    now_ms: i64,
}

pub struct RecommendationEngine {
    config: RankingConfig,
}

impl Default for RecommendationEngine {
    fn default() -> Self {
        Self::new(RankingConfig::default())
    }
}

impl RecommendationEngine {
    pub fn new(config: RankingConfig) -> Self {
        Self { config }
    }

    pub fn config(&self) -> &RankingConfig {
        &self.config
    }

    fn score_parts(&self, input: ScoreInput<'_>) -> (f64, SignalBreakdown, Vec<String>) {
        let ScoreInput {
            profile,
            topics,
            content_type,
            published_at_ms,
            source_count,
            quality,
            penalties,
            feedback,
            now_ms,
        } = input;
        let (relevance, matched_topics) = relevance(profile, topics);
        let quality_signal = quality_of(quality);
        let freshness = freshness_of(
            &self.config,
            published_at_ms,
            now_ms,
            content_type,
            quality.learning_value,
        );
        let credibility = credibility_of(quality, source_count);
        let penalty = penalty_of(penalties);
        let c = &self.config;
        let base = relevance * c.relevance_weight
            + quality_signal * c.quality_weight
            + freshness * c.freshness_weight
            + clamp01(quality.learning_value) * c.learning_weight
            + credibility * c.credibility_weight
            + feedback * c.feedback_weight;
        let score = clamp01(base * (1.0 - c.penalty_strength * penalty));
        let signals = SignalBreakdown {
            relevance,
            quality: quality_signal,
            freshness,
            learning_value: clamp01(quality.learning_value),
            credibility,
            feedback,
            penalty,
        };
        (score, signals, matched_topics)
    }

    /// Rank posts for one reader. Hidden posts/authors and
    /// "not interested" topics are excluded before scoring; severe spam
    /// is excluded as well. `now_ms` is passed in (never read from the
    /// clock) so results are reproducible in tests.
    pub fn rank_posts(
        &self,
        profile: &UserProfile,
        posts: &[Post],
        now_ms: i64,
        limit: usize,
    ) -> Result<Vec<RankedPost>, RecoError> {
        self.config.validate()?;
        profile.validate()?;
        if posts.len() > 5_000 {
            return Err(RecoError::InvalidInput("too many candidate posts".into()));
        }
        if limit == 0 {
            return Err(RecoError::InvalidInput("limit must be at least 1".into()));
        }

        let mut scored: Vec<RankedPost> = Vec::new();
        let mut seen_post_ids: BTreeSet<&str> = BTreeSet::new();
        for post in posts {
            post.validate()?;
            // Duplicate candidates (same id twice) must not show twice.
            if !seen_post_ids.insert(post.id.as_str()) {
                continue;
            }
            if profile.hidden_post_ids.contains(&post.id)
                || profile.hidden_author_ids.contains(&post.author.id)
                || post
                    .topics
                    .iter()
                    .any(|t| profile.not_interested_topics.contains(t))
            {
                continue;
            }
            if post.penalties.spam >= self.config.spam_exclude_threshold {
                continue;
            }
            let feedback = feedback_of(profile, post);
            let (mut score, signals, matched) = self.score_parts(ScoreInput {
                profile,
                topics: &post.topics,
                content_type: post.content_type,
                published_at_ms: post.published_at_ms,
                source_count: post.sources.len(),
                quality: &post.quality,
                penalties: &post.penalties,
                feedback,
                now_ms,
            });
            // Fair exposure for new creators — only when the work itself
            // shows quality. This buys a chance to be seen, not a rank.
            if post.author.is_new_creator && signals.quality >= 0.6 {
                score = clamp01(score + self.config.new_creator_bonus * signals.quality);
            }
            let explanation = explain(
                profile.is_cold_start(),
                &matched,
                &signals,
                post.sources.len(),
                &post.quality,
                &post.penalties,
                post.author.is_new_creator,
            );
            scored.push(RankedPost {
                post: post.clone(),
                score,
                adjusted_score: score,
                signals,
                explanation,
            });
        }

        Ok(greedy_diversify(scored, &self.config, limit))
    }

    /// Rank books for the learning library. Same signals as posts;
    /// freshness uses the evergreen floor, so a classic book does not
    /// sink just for being old.
    pub fn rank_books(
        &self,
        profile: &UserProfile,
        books: &[Book],
        now_ms: i64,
        limit: usize,
    ) -> Result<Vec<RankedBook>, RecoError> {
        self.config.validate()?;
        profile.validate()?;
        if books.len() > 1_000 {
            return Err(RecoError::InvalidInput("too many candidate books".into()));
        }
        if limit == 0 {
            return Err(RecoError::InvalidInput("limit must be at least 1".into()));
        }

        let mut ranked: Vec<RankedBook> = Vec::new();
        let mut seen_book_ids: BTreeSet<&str> = BTreeSet::new();
        for book in books {
            book.validate()?;
            if !seen_book_ids.insert(book.id.as_str()) {
                continue;
            }
            if profile.hidden_author_ids.contains(&book.author.id)
                || book
                    .topics
                    .iter()
                    .any(|t| profile.not_interested_topics.contains(t))
            {
                continue;
            }
            let feedback = if profile.saved_post_ids.iter().any(|id| id == &book.id) {
                0.9
            } else {
                0.5
            };
            let (score, signals, matched) = self.score_parts(ScoreInput {
                profile,
                topics: &book.topics,
                content_type: ContentType::Book,
                published_at_ms: book.published_at_ms,
                source_count: book.sources.len(),
                quality: &book.quality,
                penalties: &book.penalties,
                feedback,
                now_ms,
            });
            let explanation = explain(
                profile.is_cold_start(),
                &matched,
                &signals,
                book.sources.len(),
                &book.quality,
                &book.penalties,
                book.author.is_new_creator,
            );
            ranked.push(RankedBook {
                book: book.clone(),
                score,
                signals,
                explanation,
            });
        }

        ranked.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.book.published_at_ms.cmp(&a.book.published_at_ms))
                .then_with(|| a.book.id.cmp(&b.book.id))
        });
        ranked.truncate(limit);
        Ok(ranked)
    }
}

/// Greedy diversity pass: repeatedly pick the candidate whose score,
/// discounted by how much its topic/author already appear in the
/// chosen list, is highest. Deterministic tie-breaks throughout.
fn greedy_diversify(
    mut candidates: Vec<RankedPost>,
    config: &RankingConfig,
    limit: usize,
) -> Vec<RankedPost> {
    let mut chosen: Vec<RankedPost> = Vec::new();
    let mut topic_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut author_counts: BTreeMap<String, usize> = BTreeMap::new();

    while !candidates.is_empty() && chosen.len() < limit {
        let n = chosen.len().max(1) as f64;
        let mut best_idx = 0usize;
        let mut best_key: Option<(f64, i64, ReverseId)> = None;
        for (idx, cand) in candidates.iter().enumerate() {
            let topic_share = cand
                .post
                .topics
                .iter()
                .map(|t| topic_counts.get(t).copied().unwrap_or(0) as f64 / n)
                .fold(0.0f64, f64::max);
            let author_share = author_counts
                .get(&cand.post.author.id)
                .copied()
                .unwrap_or(0) as f64
                / n;
            let adjusted = cand.score
                - config.diversity_topic_penalty * topic_share
                - config.diversity_author_penalty * author_share;
            // Higher adjusted wins; then newer; then smaller id.
            let key = (
                adjusted,
                cand.post.published_at_ms,
                ReverseId(cand.post.id.clone()),
            );
            let better = match &best_key {
                None => true,
                Some((best_adj, best_date, best_id)) => {
                    adjusted > *best_adj
                        || (adjusted == *best_adj && cand.post.published_at_ms > *best_date)
                        || (adjusted == *best_adj
                            && cand.post.published_at_ms == *best_date
                            && ReverseId(cand.post.id.clone()) < *best_id)
                }
            };
            if better {
                best_idx = idx;
                best_key = Some(key);
            }
        }
        let mut picked = candidates.remove(best_idx);
        if let Some((adj, _, _)) = best_key {
            picked.adjusted_score = adj;
        }
        for topic in &picked.post.topics {
            *topic_counts.entry(topic.clone()).or_insert(0) += 1;
        }
        *author_counts
            .entry(picked.post.author.id.clone())
            .or_insert(0) += 1;
        chosen.push(picked);
    }
    chosen
}

/// Wrapper so `String` ids compare ascending in the tie-break tuple.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ReverseId(String);

fn credibility_label(credibility: f64) -> &'static str {
    if credibility >= 0.65 {
        "high"
    } else if credibility >= 0.35 {
        "medium"
    } else {
        "low"
    }
}

fn explain(
    cold_start: bool,
    matched_topics: &[String],
    signals: &SignalBreakdown,
    source_count: usize,
    quality: &QualitySignals,
    penalties: &super::model::PenaltySignals,
    is_new_creator: bool,
) -> Explanation {
    let mut reasons = Vec::new();
    let mut cautions = Vec::new();

    if !matched_topics.is_empty() && signals.relevance >= 0.6 {
        reasons.push(format!(
            "Matches your interest in {}",
            matched_topics.join(", ")
        ));
    }
    if signals.quality >= 0.65 {
        reasons.push("Clear, complete, and useful".to_string());
    }
    if source_count >= 2 {
        reasons.push(format!("{source_count} verifiable sources attached"));
    } else if source_count == 1 {
        reasons.push("1 verifiable source attached".to_string());
    }
    if signals.learning_value >= 0.7 {
        reasons.push("High learning value".to_string());
    }
    if signals.freshness >= 0.6 {
        reasons.push("Recent".to_string());
    }
    if cold_start {
        reasons.push("Shown to new readers: ranked by quality and learning value".to_string());
    }
    if is_new_creator && signals.quality >= 0.6 {
        reasons.push("From a new creator, given a fair chance to be seen".to_string());
    }
    let _ = quality;

    if penalties.unsupported_claims >= 0.5 {
        cautions.push(
            "Some factual claims have no sources — check them yourself before trusting".to_string(),
        );
    }
    if penalties.engagement_bait >= 0.5 || penalties.misleading_headline >= 0.5 {
        cautions.push("Headline looks like engagement bait".to_string());
    }
    if signals.credibility < 0.35 {
        cautions.push(
            "Evidence signals are weak. This is not a verdict on truth — just low transparency"
                .to_string(),
        );
    }

    Explanation {
        reasons,
        cautions,
        credibility_label: credibility_label(signals.credibility).to_string(),
        cold_start,
    }
}
