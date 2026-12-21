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

/// The library: 50+ real, useful books that are free from their
/// publishers, structured by subject and level so students can find
/// material matched to their ability. Priority is educational value:
/// textbooks and useful nonfiction first, essential classics second.
/// Every book links to the publisher's own free reading page.
pub fn demo_books(now_ms: i64) -> Vec<Book> {
    use super::model::BookLevel;

    // OpenStax textbooks (Rice University) — free web & PDF.
    // (id, title, topic, level, chapters, publisher page)
    let openstax: [(&str, &str, &str, BookLevel, u32, &str); 24] = [
        (
            "book-psychology-2e",
            "Psychology 2e",
            "psychology",
            BookLevel::Student,
            14,
            "https://openstax.org/details/books/psychology-2e",
        ),
        (
            "book-anatomy",
            "Anatomy and Physiology",
            "biology",
            BookLevel::Advanced,
            28,
            "https://openstax.org/details/books/anatomy-and-physiology",
        ),
        (
            "book-biology-2e",
            "Biology 2e",
            "biology",
            BookLevel::Student,
            20,
            "https://openstax.org/details/books/biology-2e",
        ),
        (
            "book-biology-ap",
            "Biology for AP Courses",
            "biology",
            BookLevel::Beginner,
            20,
            "https://openstax.org/details/books/biology-ap-courses",
        ),
        (
            "book-concepts-biology",
            "Concepts of Biology",
            "biology",
            BookLevel::Beginner,
            20,
            "https://openstax.org/details/books/concepts-biology",
        ),
        (
            "book-microbiology",
            "Microbiology",
            "biology",
            BookLevel::Advanced,
            17,
            "https://openstax.org/details/books/microbiology",
        ),
        (
            "book-chemistry-2e",
            "Chemistry 2e",
            "science",
            BookLevel::Student,
            21,
            "https://openstax.org/details/books/chemistry-2e",
        ),
        (
            "book-college-physics",
            "College Physics",
            "science",
            BookLevel::Student,
            31,
            "https://openstax.org/details/books/college-physics",
        ),
        (
            "book-university-physics-1",
            "University Physics Volume 1",
            "science",
            BookLevel::Advanced,
            17,
            "https://openstax.org/details/books/university-physics-volume-1",
        ),
        (
            "book-university-physics-2",
            "University Physics Volume 2",
            "science",
            BookLevel::Advanced,
            16,
            "https://openstax.org/details/books/university-physics-volume-2",
        ),
        (
            "book-astronomy",
            "Astronomy",
            "science",
            BookLevel::Beginner,
            30,
            "https://openstax.org/details/books/astronomy",
        ),
        (
            "book-earth-science",
            "Earth Science",
            "science",
            BookLevel::Beginner,
            20,
            "https://openstax.org/details/books/earth-science",
        ),
        (
            "book-calculus-1",
            "Calculus Volume 1",
            "mathematics",
            BookLevel::Advanced,
            6,
            "https://openstax.org/details/books/calculus-volume-1",
        ),
        (
            "book-calculus-2",
            "Calculus Volume 2",
            "mathematics",
            BookLevel::Advanced,
            7,
            "https://openstax.org/details/books/calculus-volume-2",
        ),
        (
            "book-calculus-3",
            "Calculus Volume 3",
            "mathematics",
            BookLevel::Advanced,
            7,
            "https://openstax.org/details/books/calculus-volume-3",
        ),
        (
            "book-elementary-algebra",
            "Elementary Algebra",
            "mathematics",
            BookLevel::Beginner,
            11,
            "https://openstax.org/details/books/elementary-algebra",
        ),
        (
            "book-college-algebra",
            "College Algebra",
            "mathematics",
            BookLevel::Beginner,
            11,
            "https://openstax.org/details/books/college-algebra",
        ),
        (
            "book-algebra-trigonometry",
            "Algebra and Trigonometry",
            "mathematics",
            BookLevel::Student,
            14,
            "https://openstax.org/details/books/algebra-and-trigonometry",
        ),
        (
            "book-precalculus",
            "Precalculus",
            "mathematics",
            BookLevel::Student,
            12,
            "https://openstax.org/details/books/precalculus",
        ),
        (
            "book-intro-statistics",
            "Introductory Statistics",
            "mathematics",
            BookLevel::Student,
            13,
            "https://openstax.org/details/books/introductory-statistics",
        ),
        (
            "book-us-history",
            "U.S. History",
            "history",
            BookLevel::Student,
            32,
            "https://openstax.org/details/books/us-history",
        ),
        (
            "book-intro-sociology",
            "Introduction to Sociology 3e",
            "sociology",
            BookLevel::Beginner,
            22,
            "https://openstax.org/details/books/introduction-to-sociology-3e",
        ),
        (
            "book-american-government",
            "American Government 3e",
            "civics",
            BookLevel::Beginner,
            17,
            "https://openstax.org/details/books/american-government-3e",
        ),
        (
            "book-principles-economics",
            "Principles of Economics 3e",
            "economics",
            BookLevel::Student,
            20,
            "https://openstax.org/details/books/principles-economics-3e",
        ),
    ];

    // Useful nonfiction & essential classics from Project Gutenberg.
    // (id, title, author, topic, level, chapters, Gutenberg ID)
    let gutenberg: [(&str, &str, &str, &str, BookLevel, u32, u32); 27] = [
        (
            "book-meditations",
            "Meditations",
            "Marcus Aurelius",
            "philosophy",
            BookLevel::Student,
            12,
            2680,
        ),
        (
            "book-art-of-war",
            "The Art of War",
            "Sun Tzu",
            "philosophy",
            BookLevel::Beginner,
            13,
            17749,
        ),
        (
            "book-self-reliance",
            "Self-Reliance",
            "Ralph Waldo Emerson",
            "philosophy",
            BookLevel::Student,
            3,
            610,
        ),
        (
            "book-franklin-autobiography",
            "Autobiography of Benjamin Franklin",
            "Benjamin Franklin",
            "history",
            BookLevel::Beginner,
            19,
            148,
        ),
        (
            "book-walden",
            "Walden",
            "Henry David Thoreau",
            "philosophy",
            BookLevel::Student,
            18,
            205,
        ),
        (
            "book-the-prince",
            "The Prince",
            "Niccolo Machiavelli",
            "philosophy",
            BookLevel::Advanced,
            26,
            1232,
        ),
        (
            "book-leviathan",
            "Leviathan",
            "Thomas Hobbes",
            "philosophy",
            BookLevel::Advanced,
            47,
            3207,
        ),
        (
            "book-beyond-good-evil",
            "Beyond Good and Evil",
            "Friedrich Nietzsche",
            "philosophy",
            BookLevel::Advanced,
            9,
            4363,
        ),
        (
            "book-pride",
            "Pride and Prejudice",
            "Jane Austen",
            "literature",
            BookLevel::Student,
            61,
            1342,
        ),
        (
            "book-frankenstein",
            "Frankenstein",
            "Mary Shelley",
            "literature",
            BookLevel::Student,
            24,
            84,
        ),
        (
            "book-alice",
            "Alice's Adventures in Wonderland",
            "Lewis Carroll",
            "literature",
            BookLevel::Beginner,
            12,
            11,
        ),
        (
            "book-sherlock",
            "The Adventures of Sherlock Holmes",
            "Arthur Conan Doyle",
            "literature",
            BookLevel::Beginner,
            12,
            1661,
        ),
        (
            "book-two-cities",
            "A Tale of Two Cities",
            "Charles Dickens",
            "literature",
            BookLevel::Student,
            45,
            98,
        ),
        (
            "book-jane-eyre",
            "Jane Eyre",
            "Charlotte Bronte",
            "literature",
            BookLevel::Student,
            38,
            1260,
        ),
        (
            "book-great-expectations",
            "Great Expectations",
            "Charles Dickens",
            "literature",
            BookLevel::Student,
            59,
            1400,
        ),
        (
            "book-moby-dick",
            "Moby Dick",
            "Herman Melville",
            "literature",
            BookLevel::Advanced,
            135,
            2701,
        ),
        (
            "book-crime-punishment",
            "Crime and Punishment",
            "Fyodor Dostoevsky",
            "literature",
            BookLevel::Advanced,
            60,
            2554,
        ),
        (
            "book-odyssey",
            "The Odyssey",
            "Homer",
            "literature",
            BookLevel::Advanced,
            24,
            1727,
        ),
        (
            "book-huckleberry-finn",
            "Adventures of Huckleberry Finn",
            "Mark Twain",
            "literature",
            BookLevel::Beginner,
            43,
            76,
        ),
        (
            "book-wuthering",
            "Wuthering Heights",
            "Emily Bronte",
            "literature",
            BookLevel::Advanced,
            34,
            768,
        ),
        (
            "book-treasure-island",
            "Treasure Island",
            "Robert Louis Stevenson",
            "literature",
            BookLevel::Beginner,
            34,
            120,
        ),
        (
            "book-time-machine",
            "The Time Machine",
            "H. G. Wells",
            "science",
            BookLevel::Beginner,
            11,
            35,
        ),
        (
            "book-little-women",
            "Little Women",
            "Louisa May Alcott",
            "literature",
            BookLevel::Beginner,
            47,
            514,
        ),
        (
            "book-anne-green-gables",
            "Anne of Green Gables",
            "Lucy Maud Montgomery",
            "literature",
            BookLevel::Beginner,
            38,
            45,
        ),
        (
            "book-secret-garden",
            "The Secret Garden",
            "Frances Hodgson Burnett",
            "literature",
            BookLevel::Beginner,
            27,
            113,
        ),
        (
            "book-christmas-carol",
            "A Christmas Carol",
            "Charles Dickens",
            "literature",
            BookLevel::Beginner,
            5,
            46,
        ),
        (
            "book-heart-of-darkness",
            "Heart of Darkness",
            "Joseph Conrad",
            "literature",
            BookLevel::Advanced,
            3,
            219,
        ),
    ];

    let mut books: Vec<Book> = Vec::with_capacity(openstax.len() + gutenberg.len() + 3);
    #[allow(clippy::too_many_arguments)]
    let make = |id: &str,
                title: &str,
                author: Author,
                description: String,
                topic: &str,
                level: BookLevel,
                chapters: u32,
                source: SourceRef,
                learning: f64,
                days_ago: i64| Book {
        id: id.to_string(),
        title: title.to_string(),
        author,
        description,
        topics: vec![topic.to_string()],
        level,
        chapters,
        sources: vec![source],
        quality: quality(0.9, 0.85, 0.9, learning, 0.85, 0.9, 0.85),
        penalties: PenaltySignals::default(),
        published_at_ms: now_ms - days_ago * DAY_MS,
    };

    for (i, (id, title, topic, level, chapters, url)) in openstax.iter().enumerate() {
        let learning = 0.88 + (i % 5) as f64 * 0.02;
        books.push(make(
            id,
            title,
            author("openstax", "OpenStax (Rice University)", false),
            format!("Free college textbook from OpenStax (Rice University): {title}. Read it free on the publisher's page."),
            topic,
            *level,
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
        BookLevel::Advanced,
        52,
        src("Caltech — read free online", "https://www.feynmanlectures.caltech.edu/"),
        0.9,
        3650,
    ));

    // Two genuinely useful free programming books (author-published online).
    books.push(make(
        "book-think-python",
        "Think Python: How to Think Like a Computer Scientist",
        author("greenteapress", "Allen B. Downey — Green Tea Press", false),
        "The free introductory Python book used in classrooms worldwide, free PDF from the publisher.".to_string(),
        "computer-science",
        BookLevel::Beginner,
        19,
        src("Green Tea Press — free PDF", "https://greenteapress.com/wp/think-python-2e/"),
        0.95,
        1800,
    ));
    books.push(make(
        "book-eloquent-javascript",
        "Eloquent JavaScript",
        author("nostarch", "Marijn Haverbeke", false),
        "A modern introduction to JavaScript, readable free online from the author.".to_string(),
        "computer-science",
        BookLevel::Student,
        21,
        src("Read free online", "https://eloquentjavascript.net/"),
        0.9,
        1800,
    ));

    for (j, (id, title, writer, topic, level, chapters, gutenberg_id)) in
        gutenberg.iter().enumerate()
    {
        let learning = 0.7 + (j % 5) as f64 * 0.04;
        books.push(make(
            id,
            title,
            author("gutenberg", &format!("{writer} — Project Gutenberg"), false),
            format!("{title} by {writer} — free to read from Project Gutenberg."),
            topic,
            *level,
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
            topic_weights.insert("economics".to_string(), 0.5);
            topic_weights.insert("sociology".to_string(), 0.4);
            topic_weights.insert("civics".to_string(), 0.4);
            topic_weights.insert("philosophy".to_string(), 0.4);
            topic_weights.insert("computer-science".to_string(), 0.5);
        }
    }
    UserProfile {
        user_id: format!("demo-{name}"),
        topic_weights,
        ..Default::default()
    }
}
