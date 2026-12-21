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

/// The library: 50+ real books that are free from their publishers.
/// OpenStax textbooks (Rice University), Caltech's Feynman Lectures,
/// and public-domain classics from Project Gutenberg. Every book links
/// to the publisher's own free reading page.
pub fn demo_books(now_ms: i64) -> Vec<Book> {
    // (id, title, topic, chapters, publisher page)
    let openstax: [(&str, &str, &str, u32, &str); 15] = [
        (
            "book-psychology-2e",
            "Psychology 2e",
            "psychology",
            14,
            "https://openstax.org/details/books/psychology-2e",
        ),
        (
            "book-anatomy",
            "Anatomy and Physiology",
            "biology",
            28,
            "https://openstax.org/details/books/anatomy-and-physiology",
        ),
        (
            "book-biology-2e",
            "Biology 2e",
            "biology",
            20,
            "https://openstax.org/details/books/biology-2e",
        ),
        (
            "book-microbiology",
            "Microbiology",
            "biology",
            17,
            "https://openstax.org/details/books/microbiology",
        ),
        (
            "book-chemistry-2e",
            "Chemistry 2e",
            "science",
            21,
            "https://openstax.org/details/books/chemistry-2e",
        ),
        (
            "book-university-physics-1",
            "University Physics Volume 1",
            "science",
            17,
            "https://openstax.org/details/books/university-physics-volume-1",
        ),
        (
            "book-university-physics-2",
            "University Physics Volume 2",
            "science",
            16,
            "https://openstax.org/details/books/university-physics-volume-2",
        ),
        (
            "book-astronomy",
            "Astronomy",
            "science",
            30,
            "https://openstax.org/details/books/astronomy",
        ),
        (
            "book-calculus-1",
            "Calculus Volume 1",
            "mathematics",
            6,
            "https://openstax.org/details/books/calculus-volume-1",
        ),
        (
            "book-calculus-2",
            "Calculus Volume 2",
            "mathematics",
            7,
            "https://openstax.org/details/books/calculus-volume-2",
        ),
        (
            "book-calculus-3",
            "Calculus Volume 3",
            "mathematics",
            7,
            "https://openstax.org/details/books/calculus-volume-3",
        ),
        (
            "book-algebra-trigonometry",
            "Algebra and Trigonometry",
            "mathematics",
            14,
            "https://openstax.org/details/books/algebra-and-trigonometry",
        ),
        (
            "book-precalculus",
            "Precalculus",
            "mathematics",
            12,
            "https://openstax.org/details/books/precalculus",
        ),
        (
            "book-intro-statistics",
            "Introductory Statistics",
            "mathematics",
            13,
            "https://openstax.org/details/books/introductory-statistics",
        ),
        (
            "book-us-history",
            "U.S. History",
            "history",
            32,
            "https://openstax.org/details/books/us-history",
        ),
    ];
    // (id, title, author, topic, chapters, Gutenberg ID)
    let gutenberg: [(&str, &str, &str, &str, u32, u32); 38] = [
        (
            "book-pride",
            "Pride and Prejudice",
            "Jane Austen",
            "literature",
            61,
            1342,
        ),
        (
            "book-frankenstein",
            "Frankenstein",
            "Mary Shelley",
            "literature",
            24,
            84,
        ),
        (
            "book-dracula",
            "Dracula",
            "Bram Stoker",
            "literature",
            27,
            345,
        ),
        (
            "book-alice",
            "Alice's Adventures in Wonderland",
            "Lewis Carroll",
            "literature",
            12,
            11,
        ),
        (
            "book-sherlock",
            "The Adventures of Sherlock Holmes",
            "Arthur Conan Doyle",
            "literature",
            12,
            1661,
        ),
        (
            "book-two-cities",
            "A Tale of Two Cities",
            "Charles Dickens",
            "literature",
            45,
            98,
        ),
        (
            "book-jane-eyre",
            "Jane Eyre",
            "Charlotte Bronte",
            "literature",
            38,
            1260,
        ),
        (
            "book-wuthering",
            "Wuthering Heights",
            "Emily Bronte",
            "literature",
            34,
            768,
        ),
        (
            "book-moby-dick",
            "Moby Dick",
            "Herman Melville",
            "literature",
            135,
            2701,
        ),
        (
            "book-great-expectations",
            "Great Expectations",
            "Charles Dickens",
            "literature",
            59,
            1400,
        ),
        (
            "book-crime-punishment",
            "Crime and Punishment",
            "Fyodor Dostoevsky",
            "literature",
            60,
            2554,
        ),
        (
            "book-odyssey",
            "The Odyssey",
            "Homer",
            "literature",
            24,
            1727,
        ),
        (
            "book-meditations",
            "Meditations",
            "Marcus Aurelius",
            "philosophy",
            12,
            2680,
        ),
        (
            "book-art-of-war",
            "The Art of War",
            "Sun Tzu",
            "philosophy",
            13,
            17749,
        ),
        (
            "book-beyond-good-evil",
            "Beyond Good and Evil",
            "Friedrich Nietzsche",
            "philosophy",
            9,
            4363,
        ),
        (
            "book-zarathustra",
            "Thus Spoke Zarathustra",
            "Friedrich Nietzsche",
            "philosophy",
            50,
            1998,
        ),
        (
            "book-the-prince",
            "The Prince",
            "Niccolò Machiavelli",
            "philosophy",
            26,
            1232,
        ),
        (
            "book-leviathan",
            "Leviathan",
            "Thomas Hobbes",
            "philosophy",
            47,
            3207,
        ),
        (
            "book-walden",
            "Walden",
            "Henry David Thoreau",
            "philosophy",
            18,
            205,
        ),
        (
            "book-treasure-island",
            "Treasure Island",
            "Robert Louis Stevenson",
            "literature",
            34,
            120,
        ),
        (
            "book-time-machine",
            "The Time Machine",
            "H. G. Wells",
            "literature",
            11,
            35,
        ),
        (
            "book-war-of-worlds",
            "The War of the Worlds",
            "H. G. Wells",
            "literature",
            17,
            36,
        ),
        (
            "book-study-scarlet",
            "A Study in Scarlet",
            "Arthur Conan Doyle",
            "literature",
            9,
            244,
        ),
        (
            "book-dorian-gray",
            "The Picture of Dorian Gray",
            "Oscar Wilde",
            "literature",
            20,
            174,
        ),
        (
            "book-heart-of-darkness",
            "Heart of Darkness",
            "Joseph Conrad",
            "literature",
            3,
            219,
        ),
        (
            "book-huckleberry-finn",
            "Adventures of Huckleberry Finn",
            "Mark Twain",
            "literature",
            43,
            76,
        ),
        (
            "book-tom-sawyer",
            "The Adventures of Tom Sawyer",
            "Mark Twain",
            "literature",
            35,
            74,
        ),
        (
            "book-peter-pan",
            "Peter Pan",
            "J. M. Barrie",
            "literature",
            17,
            16,
        ),
        (
            "book-jungle-book",
            "The Jungle Book",
            "Rudyard Kipling",
            "literature",
            12,
            236,
        ),
        (
            "book-little-women",
            "Little Women",
            "Louisa May Alcott",
            "literature",
            47,
            514,
        ),
        (
            "book-anne-green-gables",
            "Anne of Green Gables",
            "Lucy Maud Montgomery",
            "literature",
            38,
            45,
        ),
        (
            "book-secret-garden",
            "The Secret Garden",
            "Frances Hodgson Burnett",
            "literature",
            27,
            113,
        ),
        (
            "book-christmas-carol",
            "A Christmas Carol",
            "Charles Dickens",
            "literature",
            5,
            46,
        ),
        (
            "book-monte-cristo",
            "The Count of Monte Cristo",
            "Alexandre Dumas",
            "literature",
            117,
            1184,
        ),
        (
            "book-les-miserables",
            "Les Miserables",
            "Victor Hugo",
            "literature",
            48,
            135,
        ),
        (
            "book-don-quixote",
            "Don Quixote",
            "Miguel de Cervantes",
            "literature",
            126,
            996,
        ),
        (
            "book-war-and-peace",
            "War and Peace",
            "Leo Tolstoy",
            "literature",
            320,
            2600,
        ),
        (
            "book-anna-karenina",
            "Anna Karenina",
            "Leo Tolstoy",
            "literature",
            239,
            1399,
        ),
    ];

    let mut books: Vec<Book> = Vec::with_capacity(openstax.len() + gutenberg.len() + 1);
    let mut make = |id: &str,
                    title: &str,
                    author: Author,
                    description: String,
                    topic: &str,
                    chapters: u32,
                    source: SourceRef,
                    learning: f64,
                    days_ago: i64| Book {
        id: id.to_string(),
        title: title.to_string(),
        author,
        description,
        topics: vec![topic.to_string()],
        chapters,
        sources: vec![source],
        quality: quality(0.9, 0.85, 0.9, learning, 0.85, 0.9, 0.85),
        penalties: PenaltySignals::default(),
        published_at_ms: now_ms - days_ago * DAY_MS,
    };

    for (i, (id, title, topic, chapters, url)) in openstax.iter().enumerate() {
        let learning = 0.88 + (i % 5) as f64 * 0.02;
        books.push(make(
            id,
            title,
            author("openstax", "OpenStax (Rice University)", false),
            format!("Free college textbook from OpenStax (Rice University): {title}. Read it free on the publisher's page."),
            topic,
            *chapters,
            src("OpenStax — free web & PDF", url),
            learning,
            180,
        ));
    }

    books.push(make(
        "book-feynman",
        "The Feynman Lectures on Physics",
        author("caltech", "California Institute of Technology", false),
        "Richard Feynman's legendary introductory physics lectures, published free online by Caltech.".to_string(),
        "science",
        52,
        src("Caltech — read free online", "https://www.feynmanlectures.caltech.edu/"),
        0.9,
        3650,
    ));

    for (j, (id, title, writer, topic, chapters, gutenberg_id)) in gutenberg.iter().enumerate() {
        let learning = 0.7 + (j % 5) as f64 * 0.04;
        books.push(make(
            id,
            title,
            author("gutenberg", &format!("{writer} — Project Gutenberg"), false),
            format!("{title} by {writer} — free to read from Project Gutenberg."),
            topic,
            *chapters,
            src(
                "Project Gutenberg — free ebook",
                &format!("https://www.gutenberg.org/ebooks/{gutenberg_id}"),
            ),
            learning,
            3650,
        ));
    }
    books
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
            topic_weights.insert("mathematics".to_string(), 0.7);
            topic_weights.insert("history".to_string(), 0.5);
        }
        _ => {
            topic_weights.insert("psychology".to_string(), 0.9);
            topic_weights.insert("study".to_string(), 0.7);
            topic_weights.insert("biology".to_string(), 0.5);
            topic_weights.insert("science".to_string(), 0.5);
            topic_weights.insert("mathematics".to_string(), 0.6);
            topic_weights.insert("literature".to_string(), 0.5);
            topic_weights.insert("history".to_string(), 0.4);
        }
    }
    UserProfile {
        user_id: format!("demo-{name}"),
        topic_weights,
        ..Default::default()
    }
}
