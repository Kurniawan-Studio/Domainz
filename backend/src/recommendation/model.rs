//! Domain models for the information-first feed.
//!
//! These types are the contract between the main application (which owns
//! users, storage, and HTTP) and the recommendation engine (which only
//! scores what it is handed). The engine never reads a database and never
//! writes one: callers pass in profiles and posts, and get ranked posts
//! with explanations back. That boundary keeps the engine deterministic
//! and independently testable.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::RecoError;

/// How a piece of content is shaped. Tutorials and books are treated as
/// "evergreen": their freshness decays towards a floor instead of zero,
/// because old but valuable knowledge should not become invisible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Article,
    Tutorial,
    Note,
    Discussion,
    Book,
}

impl ContentType {
    pub fn is_evergreen(self) -> bool {
        matches!(
            self,
            ContentType::Tutorial | ContentType::Book | ContentType::Article
        )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Author {
    pub id: String,
    pub name: String,
    /// True when this author is new to the platform. New creators get a
    /// small, quality-gated exploration bonus so good work is not buried
    /// under established accounts.
    #[serde(default)]
    pub is_new_creator: bool,
}

/// A verifiable reference attached to a post.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceRef {
    pub title: String,
    pub url: String,
}

/// Evidence/quality signals in `0.0..=1.0`.
///
/// These describe *how the content presents its information* (complete?
/// clear? sourced? corrected?). They are deliberately NOT engagement
/// counts: likes, comments, and shares are never evidence of quality.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QualitySignals {
    pub completeness: f64,
    pub clarity: f64,
    pub usefulness: f64,
    pub learning_value: f64,
    pub evidence_quality: f64,
    pub source_transparency: f64,
    /// How well the author handles corrections (0 = never corrects).
    pub corrections_handled: f64,
}

/// Spam / bait signals in `0.0..=1.0`. Higher means worse.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct PenaltySignals {
    pub spam: f64,
    pub duplicate: f64,
    pub engagement_bait: f64,
    pub misleading_headline: f64,
    /// Factual claims made without verifiable sources.
    pub unsupported_claims: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Post {
    pub id: String,
    pub author: Author,
    pub title: String,
    pub body: String,
    /// Topic ids, e.g. `"rust"`, `"biology"`. Matching against the
    /// reader's interests drives relevance.
    pub topics: Vec<String>,
    #[serde(default = "default_content_type")]
    pub content_type: ContentType,
    /// Milliseconds since the Unix epoch.
    pub published_at_ms: i64,
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    pub quality: QualitySignals,
    #[serde(default)]
    pub penalties: PenaltySignals,
    /// Raw engagement counters, carried for transparency only. The
    /// ranking algorithm does not use them as proof of quality.
    #[serde(default)]
    pub like_count: u64,
    #[serde(default)]
    pub save_count: u64,
}

fn default_content_type() -> ContentType {
    ContentType::Article
}

/// Difficulty level of a book, so material can be matched to the
/// reader's current ability instead of overwhelming (or boring) them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum BookLevel {
    Beginner,
    #[default]
    Student,
    Advanced,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Book {
    pub id: String,
    pub title: String,
    pub author: Author,
    pub description: String,
    pub topics: Vec<String>,
    #[serde(default)]
    pub level: BookLevel,
    pub chapters: u32,
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    pub quality: QualitySignals,
    #[serde(default)]
    pub penalties: PenaltySignals,
    pub published_at_ms: i64,
}

/// What the reader has told us explicitly. Empty = cold start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UserProfile {
    #[serde(default)]
    pub user_id: String,
    /// Topic id -> interest strength in `0.0..=1.0`.
    #[serde(default)]
    pub topic_weights: BTreeMap<String, f64>,
    #[serde(default)]
    pub saved_post_ids: Vec<String>,
    #[serde(default)]
    pub hidden_post_ids: Vec<String>,
    #[serde(default)]
    pub hidden_author_ids: Vec<String>,
    #[serde(default)]
    pub not_interested_topics: Vec<String>,
}

impl UserProfile {
    pub fn is_cold_start(&self) -> bool {
        self.topic_weights.is_empty() && self.saved_post_ids.is_empty()
    }
}

/// Explicit feedback the app can send back after showing a feed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecommendationFeedback {
    Save { post_id: String },
    Hide { post_id: String },
    NotInterested { topic: String },
    HideAuthor { author_id: String },
}

/// A saved item (post or book). Mirrors the `bookmarks` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    pub user_id: String,
    pub item_id: String,
    #[serde(default = "default_content_type")]
    pub item_type: ContentType,
    pub created_at_ms: i64,
}

/// Reading progress for a book. Mirrors the `reading_progress` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReadingProgress {
    pub user_id: String,
    pub book_id: String,
    /// `0.0..=1.0`.
    pub percent: f64,
    pub updated_at_ms: i64,
}

fn check_unit(name: &str, value: f64) -> Result<(), RecoError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(RecoError::InvalidSignal(format!(
            "{name} must be a finite value in 0..=1, got {value}"
        )));
    }
    Ok(())
}

impl QualitySignals {
    pub fn validate(&self) -> Result<(), RecoError> {
        check_unit("completeness", self.completeness)?;
        check_unit("clarity", self.clarity)?;
        check_unit("usefulness", self.usefulness)?;
        check_unit("learning_value", self.learning_value)?;
        check_unit("evidence_quality", self.evidence_quality)?;
        check_unit("source_transparency", self.source_transparency)?;
        check_unit("corrections_handled", self.corrections_handled)
    }
}

impl PenaltySignals {
    pub fn validate(&self) -> Result<(), RecoError> {
        check_unit("spam", self.spam)?;
        check_unit("duplicate", self.duplicate)?;
        check_unit("engagement_bait", self.engagement_bait)?;
        check_unit("misleading_headline", self.misleading_headline)?;
        check_unit("unsupported_claims", self.unsupported_claims)
    }
}

fn validate_sources(sources: &[SourceRef]) -> Result<(), RecoError> {
    for source in sources {
        // Only ordinary web links may be shown/clicked. Reject other
        // schemes (javascript:, data:, ...) and oversized URLs outright.
        if source.url.chars().count() > 2_000
            || source
                .url
                .chars()
                .any(|c| c.is_whitespace() || c.is_control())
            || !(source.url.starts_with("https://") || source.url.starts_with("http://"))
        {
            return Err(RecoError::InvalidInput(format!(
                "source URL must be an http(s) link: {}",
                &source.url.chars().take(80).collect::<String>()
            )));
        }
        if source.title.chars().count() > 200 {
            return Err(RecoError::InvalidInput("source title is too large".into()));
        }
    }
    Ok(())
}

fn validate_topics(topics: &[String]) -> Result<(), RecoError> {
    for topic in topics {
        if topic.trim().is_empty() || topic.chars().count() > 100 {
            return Err(RecoError::InvalidInput(
                "topic ids must be 1..=100 chars".into(),
            ));
        }
    }
    Ok(())
}

impl Post {
    /// Reject untrusted input that is malformed or oversized before it
    /// reaches the scorer. Limits are generous for real posts and small
    /// enough that a hostile payload cannot waste unbounded work.
    pub fn validate(&self) -> Result<(), RecoError> {
        if self.id.trim().is_empty() || self.author.id.trim().is_empty() {
            return Err(RecoError::InvalidInput(
                "post and author ids must not be empty".into(),
            ));
        }
        if self.title.chars().count() > 200 || self.body.chars().count() > 10_000 {
            return Err(RecoError::InvalidInput(
                "post title/body is too large".into(),
            ));
        }
        if self.topics.len() > 10 || self.sources.len() > 20 {
            return Err(RecoError::InvalidInput("too many topics or sources".into()));
        }
        validate_topics(&self.topics)?;
        validate_sources(&self.sources)?;
        self.quality.validate()?;
        self.penalties.validate()
    }
}

impl Book {
    pub fn validate(&self) -> Result<(), RecoError> {
        if self.id.trim().is_empty() || self.author.id.trim().is_empty() {
            return Err(RecoError::InvalidInput(
                "book and author ids must not be empty".into(),
            ));
        }
        if self.title.chars().count() > 200 || self.description.chars().count() > 10_000 {
            return Err(RecoError::InvalidInput(
                "book title/description is too large".into(),
            ));
        }
        if self.topics.len() > 10 || self.sources.len() > 20 {
            return Err(RecoError::InvalidInput("too many topics or sources".into()));
        }
        validate_topics(&self.topics)?;
        validate_sources(&self.sources)?;
        self.quality.validate()?;
        self.penalties.validate()
    }
}

impl UserProfile {
    pub fn validate(&self) -> Result<(), RecoError> {
        for (topic, weight) in &self.topic_weights {
            check_unit(&format!("topic weight for {topic}"), *weight)?;
        }
        if self.topic_weights.len() > 100
            || self.saved_post_ids.len() > 1_000
            || self.hidden_post_ids.len() > 1_000
        {
            return Err(RecoError::InvalidInput(
                "profile lists are too large".into(),
            ));
        }
        Ok(())
    }
}
