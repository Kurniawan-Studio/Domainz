//! Evaluation scenarios for the recommendation engine.
//!
//! Each test is one named scenario from the product spec. Together
//! they are the regression baseline: if a future algorithm change
//! breaks one of these behaviours, the change must be justified and
//! this file updated deliberately.

use std::time::Instant;

use ai_code_editor_backend::recommendation::{
    RankingConfig, RecommendationEngine,
    demo::{DAY_MS, demo_books, demo_posts, demo_profile},
    engine::RankedPost,
    evaluation::evaluate,
    model::{Author, ContentType, PenaltySignals, Post, QualitySignals, UserProfile},
};

const NOW: i64 = 1_800_000_000_000;

fn rank(profile: &UserProfile, posts: &[Post]) -> Vec<RankedPost> {
    RecommendationEngine::default()
        .rank_posts(profile, posts, NOW, 50)
        .expect("ranking should succeed")
}

fn position(ranked: &[RankedPost], id: &str) -> Option<usize> {
    ranked.iter().position(|r| r.post.id == id)
}

#[test]
fn relevant_quiet_post_beats_viral_shallow_post() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let relevant = position(&ranked, "relevant-quiet").expect("relevant post shown");
    let viral = position(&ranked, "viral-shallow").expect("viral post shown");
    assert!(
        relevant < viral,
        "relevant post (pos {relevant}) must outrank viral shallow post (pos {viral})"
    );
    // Likes are not quality: the viral post carries 100k likes vs 3.
    let viral_item = &ranked[viral];
    assert!(viral_item.signals.learning_value < 0.3);
    assert!(
        !viral_item
            .explanation
            .reasons
            .iter()
            .any(|r| r.to_lowercase().contains("popular"))
    );
}

#[test]
fn old_evergreen_tutorial_still_ranks_well() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let pos = position(&ranked, "old-evergreen").expect("evergreen tutorial shown");
    let item = &ranked[pos];
    // 400 days old, but the evergreen floor keeps freshness meaningful.
    assert!(
        item.signals.freshness >= 0.35,
        "freshness {}",
        item.signals.freshness
    );
    assert!(
        pos < 6,
        "evergreen tutorial should be near the top, got pos {pos}"
    );
}

#[test]
fn repeated_author_is_diversified() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let third_repeat = position(&ranked, "repeat-3").expect("third repeat shown");
    let diverse = position(&ranked, "science-diverse").expect("diverse post shown");
    assert!(
        diverse < third_repeat,
        "a different author/topic should appear before the 3rd post from one author"
    );
    let metrics = evaluate(&ranked);
    assert!(
        metrics.top_author_share <= 0.5,
        "top author share {}",
        metrics.top_author_share
    );
    assert!(metrics.unique_authors >= 4);
}

#[test]
fn new_creator_gets_fair_exposure() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let pos = position(&ranked, "new-creator-gem").expect("new creator post shown");
    assert!(
        pos < 8,
        "new creator's good post should not be buried, got pos {pos}"
    );
    assert!(
        ranked[pos]
            .explanation
            .reasons
            .iter()
            .any(|r| r.contains("new creator"))
    );
}

#[test]
fn unsupported_claims_are_penalised_and_flagged() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let pos = position(&ranked, "unsupported-claims").expect("unsupported post shown");
    let item = &ranked[pos];
    assert!(item.signals.penalty > 0.2);
    assert!(item.signals.credibility < 0.35);
    assert_eq!(item.explanation.credibility_label, "low");
    assert!(
        item.explanation
            .cautions
            .iter()
            .any(|c| c.contains("no sources"))
    );
}

#[test]
fn spam_is_excluded() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    assert!(position(&ranked, "spam-post").is_none());
}

#[test]
fn cold_start_user_still_gets_a_quality_feed() {
    let cold = demo_profile("cold");
    assert!(cold.is_cold_start());
    let ranked = rank(&cold, &demo_posts(NOW));
    assert!(!ranked.is_empty());
    // Neutral relevance: quality/learning decide, viral still loses.
    assert_eq!(ranked[0].signals.relevance, 0.5);
    let relevant = position(&ranked, "relevant-quiet").unwrap();
    let viral = position(&ranked, "viral-shallow").unwrap();
    assert!(relevant < viral);
    assert!(ranked.iter().all(|r| r.explanation.cold_start));
}

#[test]
fn ranking_is_deterministic_and_input_order_independent() {
    let profile = demo_profile("student");
    let posts = demo_posts(NOW);
    let first = rank(&profile, &posts);
    let second = rank(&profile, &posts);
    assert_eq!(first, second);

    let mut shuffled = posts.clone();
    shuffled.reverse();
    let third = rank(&profile, &shuffled);
    let ids = |v: &[RankedPost]| v.iter().map(|r| r.post.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&first), ids(&third));
}

#[test]
fn hidden_and_not_interested_items_are_excluded() {
    let mut profile = demo_profile("student");
    profile.hidden_post_ids.push("relevant-quiet".into());
    profile.not_interested_topics.push("biology".into());
    let ranked = rank(&profile, &demo_posts(NOW));
    assert!(position(&ranked, "relevant-quiet").is_none());
    assert!(position(&ranked, "new-creator-gem").is_none());
    assert!(position(&ranked, "unsupported-claims").is_none());
}

#[test]
fn explanations_report_sources_and_matched_topics() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let top = &ranked[0];
    assert!(
        top.explanation
            .reasons
            .iter()
            .any(|r| r.contains("verifiable sources"))
    );
    assert!(
        top.explanation
            .reasons
            .iter()
            .any(|r| r.contains("Matches your interest"))
    );
}

#[test]
fn identical_posts_tie_break_by_recency_not_likes() {
    let base_quality = QualitySignals {
        completeness: 0.8,
        clarity: 0.8,
        usefulness: 0.8,
        learning_value: 0.8,
        evidence_quality: 0.8,
        source_transparency: 0.8,
        corrections_handled: 0.8,
    };
    let make = |id: &str, days_ago: i64, likes: u64| Post {
        id: id.to_string(),
        author: Author {
            id: format!("author-{id}"),
            name: id.to_string(),
            is_new_creator: false,
        },
        title: format!("Post {id}"),
        body: "body".into(),
        topics: vec!["rust".into()],
        content_type: ContentType::Note,
        published_at_ms: NOW - days_ago * DAY_MS,
        sources: vec![],
        quality: base_quality,
        penalties: PenaltySignals::default(),
        like_count: likes,
        save_count: 0,
    };
    // Same signals; only likes and dates differ. The newer, unpopular
    // post must win the tie — likes never enter the score.
    let posts = vec![make("old-popular", 5, 1_000_000), make("new-quiet", 0, 0)];
    let ranked = rank(&demo_profile("cold"), &posts);
    assert_eq!(ranked[0].post.id, "new-quiet");
}

#[test]
fn invalid_config_and_invalid_signals_are_errors_not_panics() {
    let config = RankingConfig {
        relevance_weight: 2.0,
        ..Default::default()
    };
    let engine = RecommendationEngine::new(config);
    assert!(
        engine
            .rank_posts(&demo_profile("student"), &demo_posts(NOW), NOW, 10)
            .is_err()
    );

    let mut bad = demo_posts(NOW);
    bad[0].quality.clarity = 7.0;
    assert!(
        RecommendationEngine::default()
            .rank_posts(&demo_profile("student"), &bad, NOW, 10)
            .is_err()
    );
}

#[test]
fn books_rank_by_learning_not_age() {
    let engine = RecommendationEngine::default();
    let books = engine
        .rank_books(&demo_profile("student"), &demo_books(NOW), NOW, 10)
        .unwrap();
    assert_eq!(books[0].book.id, "book-psychology-2e");
    assert!(books.iter().all(|b| b.score > 0.0));
}

#[test]
fn evaluation_metrics_are_sane() {
    let ranked = rank(&demo_profile("student"), &demo_posts(NOW));
    let metrics = evaluate(&ranked);
    assert_eq!(metrics.item_count, ranked.len());
    assert!((0.0..=1.0).contains(&metrics.avg_quality));
    assert!(
        metrics.source_coverage > 0.5,
        "coverage {}",
        metrics.source_coverage
    );
    assert!(metrics.topic_diversity > 0.3);
}

#[test]
fn ranking_is_fast_on_a_large_candidate_set() {
    let profile = demo_profile("student");
    let mut posts = demo_posts(NOW);
    for i in 0..1000 {
        let mut p = posts[i % 9].clone();
        p.id = format!("bulk-{i}");
        p.author.id = format!("bulk-author-{i}");
        posts.push(p);
    }
    let start = Instant::now();
    let ranked = RecommendationEngine::default()
        .rank_posts(&profile, &posts, NOW, 20)
        .unwrap();
    let elapsed = start.elapsed();
    assert_eq!(ranked.len(), 20);
    assert!(elapsed.as_secs() < 5, "ranking 1000 posts took {elapsed:?}");
}

#[test]
fn extreme_timestamps_do_not_panic_the_engine() {
    // Untrusted input: published_at_ms at the i64 extremes must simply
    // decay to "very old"/"brand new", never overflow.
    let mut posts = demo_posts(NOW);
    posts[0].published_at_ms = i64::MIN;
    posts[1].published_at_ms = i64::MAX;
    let ranked = rank(&demo_profile("student"), &posts);
    assert!(!ranked.is_empty());
}

#[test]
fn duplicate_candidate_ids_are_shown_once() {
    let mut posts = demo_posts(NOW);
    let dupe = posts[0].clone();
    posts.push(dupe);
    let ranked = rank(&demo_profile("student"), &posts);
    let occurrences = ranked
        .iter()
        .filter(|r| r.post.id == "relevant-quiet")
        .count();
    assert_eq!(occurrences, 1);
}

#[test]
fn non_web_source_urls_are_rejected() {
    let mut posts = demo_posts(NOW);
    posts[0].sources[0].url = "javascript:alert(1)".to_string();
    assert!(
        RecommendationEngine::default()
            .rank_posts(&demo_profile("student"), &posts, NOW, 10)
            .is_err()
    );

    // Whitespace inside an otherwise web-like URL is also rejected
    // (attribute-smuggling defense in depth).
    let mut posts = demo_posts(NOW);
    posts[0].sources[0].url = "https://example.com/a b".to_string();
    assert!(
        RecommendationEngine::default()
            .rank_posts(&demo_profile("student"), &posts, NOW, 10)
            .is_err()
    );
}

#[test]
fn library_has_more_than_fifty_real_readable_books() {
    let books = demo_books(NOW);
    assert!(
        books.len() > 150,
        "library should have 150+ books, got {}",
        books.len()
    );

    let mut ids = std::collections::BTreeSet::new();
    for book in &books {
        assert!(ids.insert(&book.id), "duplicate book id {}", book.id);
        assert!(!book.topics.is_empty(), "{} has no topic", book.id);
        assert!(
            book.sources.iter().any(|s| s.url.starts_with("https://")),
            "{} has no readable publisher link",
            book.id
        );
        book.validate().expect("every library book must validate");
    }
}
