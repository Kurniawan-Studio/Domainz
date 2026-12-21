//! Demo dataset covering the evaluation scenarios from the spec:
//! relevant-but-quiet, viral-but-shallow, old-but-evergreen, repeated
//! author, new creator, unsupported claims, and a cold-start reader.
//! Used by the API demo endpoints and by the evaluation tests.
//!
//! Books are real books that are free from their publishers (OpenStax,
//! Caltech, Project Gutenberg) — never invented titles.

use std::collections::BTreeMap;

use super::model::{
    Author, Book, ContentType, PenaltySignals, Post, QualitySignals, SourceRef, UserProfile,
};

pub const DAY_MS: i64 = 86_400_000;

fn author(id: &str, name: &str, is_new: bool) -> Author {
    Author {
        id: id.to_string(),
        name: name.to_string(),
        is_new_creator: is_new,
    }
}

fn quality(
    completeness: f64,
    clarity: f64,
    usefulness: f64,
    learning: f64,
    evidence: f64,
    transparency: f64,
    corrections: f64,
) -> QualitySignals {
    QualitySignals {
        completeness,
        clarity,
        usefulness,
        learning_value: learning,
        evidence_quality: evidence,
        source_transparency: transparency,
        corrections_handled: corrections,
    }
}

fn src(title: &str, url: &str) -> SourceRef {
    SourceRef {
        title: title.to_string(),
        url: url.to_string(),
    }
}

#[allow(clippy::too_many_arguments)]
fn post(
    id: &str,
    author: Author,
    title: &str,
    topics: &[&str],
    content_type: ContentType,
    days_ago: i64,
    now_ms: i64,
    sources: Vec<SourceRef>,
    quality: QualitySignals,
    penalties: PenaltySignals,
    like_count: u64,
) -> Post {
    Post {
        id: id.to_string(),
        author,
        title: title.to_string(),
        body: format!("{title}. A short, useful summary with checked claims."),
        topics: topics.iter().map(|t| t.to_string()).collect(),
        content_type,
        published_at_ms: now_ms - days_ago * DAY_MS,
        sources,
        quality,
        penalties,
        like_count,
        save_count: 0,
    }
}

/// The scenario posts, relative to `now_ms` so demos/tests are stable.
pub fn demo_posts(now_ms: i64) -> Vec<Post> {
    vec![
        // Highly relevant, almost no likes. Must beat the viral post.
        post(
            "relevant-quiet",
            author("maya", "Maya Chen", false),
            "How memory actually works: spaced repetition, explained with examples",
            &["psychology"],
            ContentType::Tutorial,
            2,
            now_ms,
            vec![
                src(
                    "OpenStax Psychology 2e — Memory",
                    "https://openstax.org/details/books/psychology-2e",
                ),
                src(
                    "Smithsonian: how memories form",
                    "https://www.smithsonianmag.com/science-nature/how-memories-form-180971881/",
                ),
            ],
            quality(0.9, 0.9, 0.9, 0.9, 0.85, 0.9, 0.8),
            PenaltySignals::default(),
            3,
        ),
        // Viral, shallow, bait-y. Popularity must not rescue it.
        post(
            "viral-shallow",
            author("viral", "Viral Vibes", false),
            "SHOCKING!!! This ONE trick doctors hate — you won't believe #7?!",
            &["psychology"],
            ContentType::Discussion,
            1,
            now_ms,
            vec![],
            quality(0.3, 0.4, 0.25, 0.15, 0.2, 0.1, 0.2),
            PenaltySignals {
                engagement_bait: 0.85,
                misleading_headline: 0.7,
                unsupported_claims: 0.6,
                ..Default::default()
            },
            100_000,
        ),
        // Old but evergreen and genuinely useful.
        post(
            "old-evergreen",
            author("reyes", "Prof. Daniel Reyes", false),
            "A classic guide to reading scientific papers quickly",
            &["study"],
            ContentType::Tutorial,
            400,
            now_ms,
            vec![
                src(
                    "OpenStax — study strategies",
                    "https://openstax.org/details/books/psychology-2e",
                ),
                src(
                    "Nature: how to read a paper",
                    "https://www.nature.com/articles/d41586-018-07672-7",
                ),
            ],
            quality(0.95, 0.9, 0.95, 0.95, 0.9, 0.95, 0.9),
            PenaltySignals::default(),
            50,
        ),
        // Three posts from one author on one topic (diversity test).
        post(
            "repeat-1",
            author("tono", "Tono", false),
            "Study tip #1: test yourself instead of re-reading",
            &["psychology"],
            ContentType::Note,
            3,
            now_ms,
            vec![src(
                "OpenStax Psychology 2e",
                "https://openstax.org/details/books/psychology-2e",
            )],
            quality(0.75, 0.8, 0.7, 0.6, 0.6, 0.6, 0.5),
            PenaltySignals::default(),
            20,
        ),
        post(
            "repeat-2",
            author("tono", "Tono", false),
            "Study tip #2: space your reviews over days",
            &["psychology"],
            ContentType::Note,
            2,
            now_ms,
            vec![src(
                "OpenStax Psychology 2e",
                "https://openstax.org/details/books/psychology-2e",
            )],
            quality(0.75, 0.8, 0.7, 0.6, 0.6, 0.6, 0.5),
            PenaltySignals::default(),
            25,
        ),
        post(
            "repeat-3",
            author("tono", "Tono", false),
            "Study tip #3: explain it back in your own words",
            &["psychology"],
            ContentType::Note,
            1,
            now_ms,
            vec![src(
                "OpenStax Psychology 2e",
                "https://openstax.org/details/books/psychology-2e",
            )],
            quality(0.75, 0.8, 0.7, 0.6, 0.6, 0.6, 0.5),
            PenaltySignals::default(),
            30,
        ),
        // New creator with valuable, sourced work.
        post(
            "new-creator-gem",
            author("ana", "Ana Luz", true),
            "Photosynthesis explained with a kitchen analogy",
            &["biology"],
            ContentType::Article,
            1,
            now_ms,
            vec![
                src(
                    "OpenStax Biology 2e",
                    "https://openstax.org/details/books/biology-2e",
                ),
                src(
                    "Khan Academy: photosynthesis",
                    "https://www.khanacademy.org/science/biology/photosynthesis-in-plants",
                ),
            ],
            quality(0.85, 0.9, 0.8, 0.85, 0.8, 0.85, 0.7),
            PenaltySignals::default(),
            0,
        ),
        // Factual claims with no sources at all.
        post(
            "unsupported-claims",
            author("klaim", "Fast Claims", false),
            "Coffee removes all toxins from your body in 1 hour, study finds",
            &["biology"],
            ContentType::Article,
            1,
            now_ms,
            vec![],
            quality(0.5, 0.6, 0.5, 0.4, 0.15, 0.1, 0.3),
            PenaltySignals {
                unsupported_claims: 0.9,
                ..Default::default()
            },
            500,
        ),
        // A different topic with solid quality (diversity anchor).
        post(
            "science-diverse",
            author("rina", "Rina", false),
            "Why the sky is blue, in 5 minutes",
            &["science"],
            ContentType::Article,
            4,
            now_ms,
            vec![
                src(
                    "The Feynman Lectures — light & color",
                    "https://www.feynmanlectures.caltech.edu/",
                ),
                src(
                    "Met Office: why is the sky blue?",
                    "https://www.metoffice.gov.uk/weather/learn-about-weather/atmosphere/why-is-the-sky-blue",
                ),
            ],
            quality(0.8, 0.85, 0.8, 0.75, 0.75, 0.8, 0.7),
            PenaltySignals::default(),
            40,
        ),
        // Blatant spam: must be excluded entirely.
        post(
            "spam-post",
            author("spammy", "PromoMan", false),
            "BUY NOW 99% OFF click here!!!",
            &["psychology"],
            ContentType::Note,
            0,
            now_ms,
            vec![],
            quality(0.1, 0.2, 0.1, 0.05, 0.05, 0.05, 0.0),
            PenaltySignals {
                spam: 0.98,
                engagement_bait: 0.9,
                ..Default::default()
            },
            999,
        ),
    ]
}

/// Real books that are free from their publishers. Author = publisher or
/// rights holder; the source link is the publisher's own page.
pub fn demo_books(now_ms: i64) -> Vec<Book> {
    #[allow(clippy::too_many_arguments)]
    let make = |id: &str,
                title: &str,
                author: Author,
                description: &str,
                topics: &[&str],
                chapters: u32,
                source: SourceRef,
                quality: QualitySignals,
                days_ago: i64| Book {
        id: id.to_string(),
        title: title.to_string(),
        author,
        description: description.to_string(),
        topics: topics.iter().map(|t| t.to_string()).collect(),
        chapters,
        sources: vec![source],
        quality,
        penalties: PenaltySignals::default(),
        published_at_ms: now_ms - days_ago * DAY_MS,
    };
    vec![
        make(
            "book-psychology-2e",
            "Psychology 2e",
            author("openstax", "OpenStax (Rice University)", false),
            "The free introductory psychology textbook used by colleges worldwide — brain, memory, learning, and behavior. Free web and PDF editions from the publisher.",
            &["psychology"],
            14,
            src(
                "OpenStax — free web & PDF",
                "https://openstax.org/details/books/psychology-2e",
            ),
            quality(0.95, 0.9, 0.95, 0.95, 0.9, 0.95, 0.9),
            180,
        ),
        make(
            "book-anatomy",
            "Anatomy and Physiology",
            author("openstax", "OpenStax (Rice University)", false),
            "Free textbook covering the human body systems, from cells to organs. Free web and PDF editions from the publisher.",
            &["biology"],
            28,
            src(
                "OpenStax — free web & PDF",
                "https://openstax.org/details/books/anatomy-and-physiology",
            ),
            quality(0.9, 0.85, 0.9, 0.9, 0.85, 0.9, 0.85),
            365,
        ),
        make(
            "book-feynman",
            "The Feynman Lectures on Physics",
            author("caltech", "California Institute of Technology", false),
            "Richard Feynman's legendary introductory physics lectures, published free online by Caltech.",
            &["science"],
            52,
            src(
                "Caltech — read free online",
                "https://www.feynmanlectures.caltech.edu/",
            ),
            quality(0.95, 0.85, 0.8, 0.9, 0.9, 0.95, 0.8),
            3650,
        ),
        make(
            "book-pride",
            "Pride and Prejudice",
            author("gutenberg", "Jane Austen — Project Gutenberg", false),
            "Jane Austen's classic novel, free in the public domain from Project Gutenberg.",
            &["literature"],
            61,
            src(
                "Project Gutenberg — free ebook",
                "https://www.gutenberg.org/ebooks/1342",
            ),
            quality(0.85, 0.8, 0.75, 0.7, 0.8, 0.9, 0.9),
            7300,
        ),
    ]
}

/// Demo reader profiles by name: `student` (default), `cold` (beginner),
/// `researcher` (advanced).
pub fn demo_profile(name: &str) -> UserProfile {
    let mut topic_weights = BTreeMap::new();
    match name {
        "cold" => {}
        "researcher" => {
            topic_weights.insert("science".to_string(), 0.9);
            topic_weights.insert("biology".to_string(), 0.7);
            topic_weights.insert("psychology".to_string(), 0.5);
        }
        _ => {
            topic_weights.insert("psychology".to_string(), 0.9);
            topic_weights.insert("study".to_string(), 0.7);
            topic_weights.insert("biology".to_string(), 0.5);
            topic_weights.insert("science".to_string(), 0.5);
        }
    }
    UserProfile {
        user_id: format!("demo-{name}"),
        topic_weights,
        ..Default::default()
    }
}
