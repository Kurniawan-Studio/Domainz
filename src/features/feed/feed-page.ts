/**
 * DomainZ learning home: Feed + Books.
 *
 * Ranking is done by the Rust engine (`GET /api/feed`, `GET /api/books`);
 * this page only renders what the engine returns — including its
 * explanations — and records explicit feedback (save/hide) locally for
 * now. When the backend is offline it falls back to a small built-in
 * demo dataset so the page still teaches the idea, clearly labelled.
 * Books are real books from free foreign publishers (OpenStax, Caltech,
 * Project Gutenberg) — never invented titles. All post/book text goes
 * through `textContent`, never `innerHTML`.
 */

export interface SourceItem {
  title: string;
  url: string;
}

export interface PostItem {
  id: string;
  author: { id: string; name: string; is_new_creator: boolean };
  title: string;
  body: string;
  topics: string[];
  content_type: string;
  published_at_ms: number;
  sources: SourceItem[];
}

export interface Signals {
  relevance: number;
  quality: number;
  freshness: number;
  learning_value: number;
  credibility: number;
  feedback: number;
  penalty: number;
}

export interface Explanation {
  reasons: string[];
  cautions: string[];
  credibility_label: string;
  cold_start: boolean;
}

export interface RankedPostItem {
  post: PostItem;
  score: number;
  adjusted_score: number;
  signals: Signals;
  explanation: Explanation;
}

export interface BookItem {
  id: string;
  title: string;
  author: { id: string; name: string; is_new_creator: boolean };
  description: string;
  topics: string[];
  level: string;
  chapters: number;
  sources: SourceItem[];
  published_at_ms: number;
}

export interface RankedBookItem {
  book: BookItem;
  score: number;
  signals: Signals;
  explanation: Explanation;
}

type ProfileName = 'student' | 'cold' | 'researcher';
type Tab = 'feed' | 'book';

const SAVED_KEY = 'domain.feed.saved';
const HIDDEN_KEY = 'domain.feed.hidden';
const PROGRESS_KEY = 'domain.books.progress';
const BOOK_SAVED_KEY = 'domain.books.saved';
const TIMEOUT_MS = 4_000;

export async function fetchFeed(profile: ProfileName): Promise<RankedPostItem[]> {
  try {
    const data = await fetchJson(`/api/feed?profile=${profile}&limit=20`);
    const items = (data as { items?: RankedPostItem[] }).items;
    if (Array.isArray(items) && items.length > 0) return items;
    throw new Error('empty feed');
  } catch {
    return fallbackFeed();
  }
}

export async function fetchBooks(profile: ProfileName): Promise<RankedBookItem[]> {
  try {
    const data = await fetchJson(`/api/books?profile=${profile}&limit=250`);
    const items = (data as { items?: RankedBookItem[] }).items;
    if (Array.isArray(items) && items.length > 0) return items;
    throw new Error('empty books');
  } catch {
    return fallbackBooks();
  }
}

async function fetchJson(path: string): Promise<unknown> {
  const controller = new AbortController();
  const timer = globalThis.setTimeout(() => controller.abort(), TIMEOUT_MS);
  try {
    const configured = import.meta.env.VITE_API_BASE_URL?.trim().replace(/\/$/, '') ?? '';
    const response = await fetch(`${configured}${path}`, {
      headers: { Accept: 'application/json' },
      signal: controller.signal,
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    return (await response.json()) as unknown;
  } finally {
    globalThis.clearTimeout(timer);
  }
}

function signals(partial: Partial<Signals>): Signals {
  return {
    relevance: 0.5, quality: 0.5, freshness: 0.5, learning_value: 0.5,
    credibility: 0.5, feedback: 0.5, penalty: 0,
    ...partial,
  };
}

function fallbackPost(
  id: string, authorName: string, title: string, body: string,
  topics: string[], sources: number,
): RankedPostItem {
  return {
    post: {
      id, author: { id, name: authorName, is_new_creator: false },
      title, body, topics, content_type: 'article',
      published_at_ms: Date.now() - 86_400_000,
      sources: Array.from({ length: sources }, (_, i) => ({
        title: `Reference ${i + 1}`, url: `https://example.org/ref-${i + 1}`,
      })),
    },
    score: 0.8, adjusted_score: 0.8,
    signals: signals({ relevance: 0.9, quality: 0.9, learning_value: 0.9, credibility: 0.85 }),
    explanation: {
      reasons: ['Offline example: relevant, clear content with sources'],
      cautions: [], credibility_label: 'high', cold_start: false,
    },
  };
}

/** Offline demo order already reflects the engine's philosophy:
 *  relevant & useful first, viral-but-shallow last. */
export function fallbackFeed(): RankedPostItem[] {
  return [
    fallbackPost('relevant-quiet', 'Maya Chen', 'How memory actually works: spaced repetition, explained',
      'Why forgetting follows a curve — and the simple review schedule that beats it.', ['psychology'], 2),
    fallbackPost('old-evergreen', 'Prof. Daniel Reyes', 'A classic guide to reading scientific papers quickly',
      'A years-old method that still teaches you to extract the claim, evidence, and limits fast.', ['study'], 3),
    fallbackPost('new-creator-gem', 'Ana Luz (new)', 'Photosynthesis explained with a kitchen analogy',
      'A new creator with a clear explanation and sources you can check.', ['biology'], 2),
    fallbackPost('viral-shallow', 'Viral Vibes', 'SHOCKING!!! This ONE trick doctors hate?!',
      'Loud headline, thin content, zero sources. Many likes ≠ much value.', ['psychology'], 0),
  ].map((item, i) => ({
    ...item,
    score: 0.85 - i * 0.15,
    adjusted_score: 0.85 - i * 0.15,
    explanation: i === 3
      ? { ...item.explanation, reasons: [], cautions: ['Offline example: claims without sources — check them yourself'], credibility_label: 'low' }
      : item.explanation,
  }));
}

export function fallbackBooks(): RankedBookItem[] {
  const make = (
    id: string, title: string, authorName: string, description: string,
    topics: string[], level: string, chapters: number, sourceTitle: string, sourceUrl: string,
  ): RankedBookItem => ({
    book: {
      id, title, author: { id, name: authorName, is_new_creator: false },
      description, topics, level, chapters, sources: [{ title: sourceTitle, url: sourceUrl }],
      published_at_ms: Date.now() - 86_400_000 * 30,
    },
    score: 0.85,
    signals: signals({ relevance: 0.9, quality: 0.9, learning_value: 0.95, credibility: 0.85 }),
    explanation: { reasons: ['High learning value', 'Free from the publisher — verifiable source attached'], cautions: [], credibility_label: 'high', cold_start: false },
  });
  // Real books, free from their publishers. No invented titles.
  return [
    make('book-psychology-2e', 'Psychology 2e', 'OpenStax (Rice University)',
      'The free introductory psychology textbook used by colleges worldwide — brain, memory, learning, and behavior.',
      ['psychology'], 'student', 14, 'OpenStax — free web & PDF', 'https://openstax.org/details/books/psychology-2e'),
    make('book-anatomy', 'Anatomy and Physiology', 'OpenStax (Rice University)',
      'Free textbook covering the human body systems, from cells to organs.',
      ['biology'], 'advanced', 28, 'OpenStax — free web & PDF', 'https://openstax.org/details/books/anatomy-and-physiology'),
    make('book-feynman', 'The Feynman Lectures on Physics', 'California Institute of Technology',
      'Richard Feynman’s legendary lectures, published free online by Caltech.',
      ['science'], 'advanced', 52, 'Caltech — read free online', 'https://www.feynmanlectures.caltech.edu/'),
    make('book-pride', 'Pride and Prejudice', 'Jane Austen (Project Gutenberg)',
      'The classic novel, free in the public domain from Project Gutenberg.',
      ['literature'], 'student', 61, 'Project Gutenberg — free ebook', 'https://www.gutenberg.org/ebooks/1342'),
  ];
}

// --- local feedback storage (saved / hidden / reading progress) ---

function readList(key: string): string[] {
  try {
    const raw = globalThis.localStorage?.getItem(key);
    const parsed: unknown = raw ? JSON.parse(raw) : [];
    return Array.isArray(parsed) ? parsed.filter((v): v is string => typeof v === 'string') : [];
  } catch {
    return [];
  }
}

function writeList(key: string, values: string[]): void {
  try {
    globalThis.localStorage?.setItem(key, JSON.stringify(values));
  } catch {
    /* storage unavailable (private mode): feedback just won't persist */
  }
}

function readProgress(): Record<string, number> {
  try {
    const raw = globalThis.localStorage?.getItem(PROGRESS_KEY);
    const parsed: unknown = raw ? JSON.parse(raw) : {};
    if (!parsed || typeof parsed !== 'object') return {};
    // Sanitize: corrupted/manual edits must never produce NaN widths.
    const clean: Record<string, number> = {};
    for (const [key, value] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof value === 'number' && Number.isFinite(value)) {
        clean[key] = Math.min(1, Math.max(0, value));
      }
    }
    return clean;
  } catch {
    return {};
  }
}

// --- page ---

export function mountFeedPage(root: HTMLElement): void {
  root.replaceChildren();
  let tab: Tab = 'feed';
  let profile: ProfileName = 'student';
  let posts: RankedPostItem[] = [];
  let books: RankedBookItem[] = [];
  let saved = new Set(readList(SAVED_KEY));
  let savedBooks = new Set(readList(BOOK_SAVED_KEY));
  let bookFilter: 'all' | 'saved' = 'all';
  let bookQuery = '';
  let bookTopic = 'all';
  let bookLevel = 'all';
  let feedTopic = 'all';
  let reloadSeq = 0;
  const hidden = new Set(readList(HIDDEN_KEY));
  const progress = readProgress();

  const shell = el('div', 'feed-shell');
  const header = el('header', 'feed-header');
  const back = document.createElement('a');
  back.className = 'feed-back';
  back.textContent = 'DomainZ';
  back.href = './';
  const titleWrap = el('div');
  titleWrap.append(
    el('h1', 'feed-title', 'Learn something useful today'),
    el('p', 'feed-subtitle', 'Material matched to your level and interests. Useful information > real learning > healthy discovery — viral likes never make content good.'),
  );
  const profileLabel = el('label', 'feed-profile-label', 'My level: ');
  const profileSelect = document.createElement('select');
  profileSelect.className = 'feed-profile-select';
  profileSelect.setAttribute('aria-label', 'Reader level');
  for (const [value, label] of [['cold', 'Beginner (just starting)'], ['student', 'Student'], ['researcher', 'Advanced']] as Array<[ProfileName, string]>) {
    const option = document.createElement('option');
    option.value = value;
    option.textContent = label;
    profileSelect.append(option);
  }
  profileSelect.value = profile;
  profileLabel.append(profileSelect);
  header.append(back, titleWrap, profileLabel);

  const tabs = el('div', 'feed-tabs');
  tabs.setAttribute('role', 'tablist');
  const feedTab = tabButton('Feed', () => setTab('feed'));
  const bookTab = tabButton('Books', () => setTab('book'));
  tabs.append(feedTab, bookTab);

  const status = el('p', 'feed-status', 'Loading…');
  const list = el('section', 'feed-list');

  // Book controls live outside the list so typing in search never loses
  // focus when the list re-renders.
  const bookControls = el('div', 'feed-book-controls');
  bookControls.hidden = true;
  const bookSearch = document.createElement('input');
  bookSearch.type = 'search';
  bookSearch.className = 'feed-search';
  bookSearch.placeholder = 'Search by title or author…';
  bookSearch.setAttribute('aria-label', 'Search books');
  bookSearch.dataset.bookSearch = '';
  bookSearch.addEventListener('input', () => {
    bookQuery = bookSearch.value.trim().toLowerCase();
    renderList();
  });
  const topicChips = el('div', 'feed-topic-row');
  const levelChips = el('div', 'feed-topic-row');
  bookControls.append(bookSearch, topicChips, levelChips);

  const feedTopicRow = el('div', 'feed-topic-row');
  feedTopicRow.setAttribute('aria-label', 'Filter feed by topic');

  shell.append(header, tabs, status, feedTopicRow, bookControls, list);
  root.append(shell);

  function tabButton(label: string, onClick: () => void): HTMLButtonElement {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'button button--quiet';
    button.textContent = label;
    button.setAttribute('role', 'tab');
    button.addEventListener('click', onClick);
    return button;
  }

  function setTab(next: Tab): void {
    tab = next;
    feedTab.dataset.active = String(tab === 'feed');
    bookTab.dataset.active = String(tab === 'book');
    bookControls.hidden = tab !== 'book';
    feedTopicRow.hidden = tab !== 'feed';
    renderList();
  }

  async function reload(): Promise<void> {
    const seq = ++reloadSeq;
    status.textContent = 'Loading…';
    const [nextPosts, nextBooks] = await Promise.all([fetchFeed(profile), fetchBooks(profile)]);
    if (seq !== reloadSeq) return; // a newer reload superseded this one
    posts = nextPosts;
    books = nextBooks;
    status.textContent = posts.length === 0
      ? 'No content yet.'
      : `${posts.length} items ranked by the Rust engine for relevance, quality, and learning value — not likes.`;
    renderList();
  }

  function renderList(): void {
    list.replaceChildren();
    if (tab === 'feed') {
      feedTopicRow.replaceChildren();
      const feedTopics = [...new Set(posts.flatMap((p) => p.post.topics))].sort();
      for (const topic of ['all', ...feedTopics]) {
        const chip = document.createElement('button');
        chip.type = 'button';
        chip.className = 'button button--quiet';
        chip.textContent = topic === 'all' ? 'All topics' : `#${topic}`;
        chip.dataset.active = String(feedTopic === topic);
        chip.addEventListener('click', () => {
          feedTopic = topic;
          renderList();
        });
        feedTopicRow.append(chip);
      }
      let visible = posts.filter((p) => !hidden.has(p.post.id));
      if (feedTopic !== 'all') visible = visible.filter((p) => p.post.topics.includes(feedTopic));
      if (visible.length === 0) {
        list.append(
          el(
            'p',
            'feed-empty',
            feedTopic !== 'all'
              ? 'No posts in this topic yet. Try another topic.'
              : 'Everything is hidden. Good — you stay in control.',
          ),
        );
      }
      for (const item of visible) list.append(postCard(item));
    } else {
      const filterBar = el('div', 'feed-tabs');
      const allButton = document.createElement('button');
      allButton.type = 'button';
      allButton.className = 'button button--quiet';
      allButton.textContent = `All books (${books.length})`;
      allButton.dataset.active = String(bookFilter === 'all');
      allButton.addEventListener('click', () => {
        bookFilter = 'all';
        renderList();
      });
      const savedButton = document.createElement('button');
      savedButton.type = 'button';
      savedButton.className = 'button button--quiet';
      savedButton.textContent = `★ Saved (${savedBooks.size})`;
      savedButton.dataset.active = String(bookFilter === 'saved');
      savedButton.addEventListener('click', () => {
        bookFilter = 'saved';
        renderList();
      });
      filterBar.append(allButton, savedButton);
      list.append(filterBar);

      // Topic chips (rebuilt each render; the search input lives outside
      // this list, so rebuilding never steals focus from typing).
      topicChips.replaceChildren();
      const topics = [...new Set(books.flatMap((b) => b.book.topics))].sort();
      for (const topic of ['all', ...topics]) {
        const chip = document.createElement('button');
        chip.type = 'button';
        chip.className = 'button button--quiet';
        chip.textContent = topic === 'all' ? 'All topics' : `#${topic}`;
        chip.dataset.active = String(bookTopic === topic);
        chip.addEventListener('click', () => {
          bookTopic = topic;
          renderList();
        });
        topicChips.append(chip);
      }

      levelChips.replaceChildren();
      for (const level of ['all', 'beginner', 'student', 'advanced']) {
        const chip = document.createElement('button');
        chip.type = 'button';
        chip.className = 'button button--quiet';
        chip.textContent = level === 'all' ? 'All levels' : levelLabel(level);
        chip.dataset.active = String(bookLevel === level);
        chip.addEventListener('click', () => {
          bookLevel = level;
          renderList();
        });
        levelChips.append(chip);
      }

      let visible = bookFilter === 'saved' ? books.filter((b) => savedBooks.has(b.book.id)) : books;
      if (bookTopic !== 'all') visible = visible.filter((b) => b.book.topics.includes(bookTopic));
      if (bookLevel !== 'all') visible = visible.filter((b) => b.book.level === bookLevel);
      if (bookQuery) {
        visible = visible.filter(
          (b) =>
            b.book.title.toLowerCase().includes(bookQuery) ||
            b.book.author.name.toLowerCase().includes(bookQuery),
        );
      }
      if (visible.length === 0) {
        list.append(
          el(
            'p',
            'feed-empty',
            bookQuery || bookTopic !== 'all' || bookLevel !== 'all'
              ? 'No books match that search. Try another word or topic.'
              : 'No saved books yet. Tap "Save book" on any book and it will wait for you here.',
          ),
        );
      }
      for (const item of visible) list.append(bookCard(item));
    }
  }

  function postCard(item: RankedPostItem): HTMLElement {
    const { post } = item;
    const card = el('article', 'feed-card');
    const top = el('div', 'feed-card-top');
    top.append(
      el('span', 'feed-author', post.author.name),
      el('span', 'feed-date', formatDate(post.published_at_ms)),
      credibilityChip(item.explanation.credibility_label),
    );
    card.append(top, el('h2', 'feed-card-title', post.title), el('p', 'feed-card-body', post.body));

    const chips = el('div', 'feed-chips');
    for (const topic of post.topics) chips.append(el('span', 'feed-chip', `#${topic}`));
    card.append(chips);

    if (item.explanation.reasons.length > 0) {
      const reasons = el('ul', 'feed-reasons');
      for (const reason of item.explanation.reasons) reasons.append(el('li', undefined, `✓ ${reason}`));
      card.append(reasons);
    }
    // Transparent signal breakdown: exactly why this ranked here.
    const bars = el('div', 'feed-signals');
    for (const [label, value] of [
      ['Relevance', item.signals.relevance],
      ['Quality', item.signals.quality],
      ['Learning', item.signals.learning_value],
      ['Credibility', item.signals.credibility],
    ] as const) {
      const row = el('div', 'feed-signal-row');
      const track = el('div', 'feed-signal-track');
      const fill = el('div', 'feed-signal-fill');
      fill.style.width = `${Math.round(Math.min(1, Math.max(0, value)) * 100)}%`;
      track.append(fill);
      row.append(el('span', 'feed-signal-label', `${label} ${Math.round(value * 100)}%`), track);
      bars.append(row);
    }
    card.append(bars);

    for (const caution of item.explanation.cautions) {
      card.append(el('p', 'feed-caution', `⚠ ${caution}`));
    }

    const sourceRow = el('div', 'feed-sources');
    for (const source of post.sources) {
      if (!source.url.startsWith('https://')) continue;
      const link = document.createElement('a');
      link.href = source.url;
      link.target = '_blank';
      link.rel = 'noreferrer noopener';
      link.textContent = `Source: ${source.title}`;
      sourceRow.append(link);
    }
    if (sourceRow.childNodes.length > 0) card.append(sourceRow);

    const actions = el('div', 'feed-actions');
    const saveButton = document.createElement('button');
    saveButton.type = 'button';
    saveButton.className = 'button button--quiet';
    const refreshSave = (): void => {
      saveButton.textContent = saved.has(post.id) ? '★ Saved' : 'Save';
    };
    refreshSave();
    saveButton.addEventListener('click', () => {
      if (saved.has(post.id)) saved.delete(post.id); else saved.add(post.id);
      writeList(SAVED_KEY, [...saved]);
      refreshSave();
    });
    const hideButton = document.createElement('button');
    hideButton.type = 'button';
    hideButton.className = 'button button--quiet';
    hideButton.textContent = 'Not interested';
    hideButton.addEventListener('click', () => {
      hidden.add(post.id);
      writeList(HIDDEN_KEY, [...hidden]);
      renderList();
    });
    const score = el('span', 'feed-score', `Information score ${Math.round(item.score * 100)}%`);
    actions.append(score, saveButton, hideButton);
    card.append(actions);
    return card;
  }

  function bookCard(item: RankedBookItem): HTMLElement {
    const { book } = item;
    const card = el('article', 'feed-card');
    const percent = Math.min(1, Math.max(0, progress[book.id] ?? 0));
    const cover = el('div', 'book-cover', book.title);
    cover.style.background = coverGradient(book.topics[0] ?? '');
    card.append(cover);
    card.append(
      el('h2', 'feed-card-title', book.title),
      el('p', 'feed-card-body', book.description),
      el('p', 'feed-meta', `${book.author.name}${book.chapters > 0 ? ` • ${book.chapters} chapters` : ''} • Learning value ${Math.round(item.signals.learning_value * 100)}%`),
    );
    const chips = el('div', 'feed-chips');
    for (const topic of book.topics) chips.append(el('span', 'feed-chip', `#${topic}`));
    chips.append(el('span', 'feed-chip feed-chip--level', levelLabel(book.level)));
    card.append(chips);

    const sourceRow = el('div', 'feed-sources');
    for (const source of book.sources) {
      if (!source.url.startsWith('https://')) continue;
      const link = document.createElement('a');
      link.href = source.url;
      link.target = '_blank';
      link.rel = 'noreferrer noopener';
      link.textContent = `Read free at publisher: ${source.title}`;
      sourceRow.append(link);
    }
    if (sourceRow.childNodes.length > 0) card.append(sourceRow);

    const barOuter = el('div', 'feed-progress');
    const bar = el('div', 'feed-progress-bar');
    bar.style.width = `${Math.round(percent * 100)}%`;
    barOuter.append(bar);
    const label = el('span', 'feed-meta', `Reading progress: ${Math.round(percent * 100)}%`);
    const readButton = document.createElement('button');
    readButton.type = 'button';
    readButton.className = 'button button--primary';
    readButton.textContent = percent >= 1 ? 'Finished ✓' : 'Continue reading (+10%)';
    readButton.disabled = percent >= 1;
    readButton.addEventListener('click', () => {
      progress[book.id] = Math.min(1, (progress[book.id] ?? 0) + 0.1);
      try {
        globalThis.localStorage?.setItem(PROGRESS_KEY, JSON.stringify(progress));
      } catch { /* ignore */ }
      renderList();
    });
    const actions = el('div', 'feed-actions');
    if (MIRRORED_BOOK_IDS.has(book.id)) {
      const readHere = document.createElement('button');
      readHere.type = 'button';
      readHere.className = 'button button--primary';
      readHere.textContent = 'Read here';
      readHere.addEventListener('click', () => {
        mountBookReader(list, book, renderList);
      });
      actions.append(readHere);
    }
    const publisherSource = book.sources.find((s) => s.url.startsWith('https://'));
    if (publisherSource) {
      const readLink = document.createElement('a');
      readLink.href = publisherSource.url;
      readLink.target = '_blank';
      readLink.rel = 'noreferrer noopener';
      readLink.className = 'button button--primary feed-read-link';
      readLink.textContent = 'Read free ↗';
      actions.append(readLink);
    }
    const saveBookButton = document.createElement('button');
    saveBookButton.type = 'button';
    saveBookButton.className = 'button button--quiet';
    const refreshSaveBook = (): void => {
      saveBookButton.textContent = savedBooks.has(book.id) ? '★ Saved' : 'Save book';
    };
    refreshSaveBook();
    saveBookButton.addEventListener('click', () => {
      if (savedBooks.has(book.id)) savedBooks.delete(book.id);
      else savedBooks.add(book.id);
      writeList(BOOK_SAVED_KEY, [...savedBooks]);
      if (bookFilter === 'saved') renderList();
      else refreshSaveBook();
    });
    actions.append(saveBookButton, readButton);
    card.append(barOuter, label, actions);
    return card;
  }

  profileSelect.addEventListener('change', () => {
    profile = profileSelect.value as ProfileName;
    void reload();
  });

  setTab('feed');
  void reload();
}

/**
 * Books whose full text is mirrored inside DomainZ at build time
 * (public-domain Project Gutenberg texts only — see
 * scripts/fetch-free-books.mjs). Everything else links to its publisher.
 */
export const MIRRORED_BOOK_IDS = new Set([
  'book-pride', 'book-frankenstein', 'book-alice', 'book-sherlock',
  'book-jane-eyre', 'book-great-expectations', 'book-meditations',
  'book-art-of-war', 'book-walden', 'book-huckleberry-finn',
  'book-treasure-island', 'book-christmas-carol', 'book-time-machine',
  'book-secret-garden',
  'book-g345', 'book-g64317', 'book-g1184', 'book-g135', 'book-g1727',
  'book-g2554', 'book-g2701', 'book-g98', 'book-g236', 'book-g74',
  'book-g16', 'book-g174',
]);

export interface ReaderTheme {
  id: string;
  label: string;
  background: string;
  color: string;
}

export const READER_THEMES: ReaderTheme[] = [
  { id: 'light', label: 'Light', background: '#ffffff', color: '#17241c' },
  { id: 'sepia', label: 'Sepia', background: '#f7ecd2', color: '#3d2c14' },
  { id: 'forest', label: 'Forest', background: '#e8f3e9', color: '#17301d' },
  { id: 'night', label: 'Night', background: '#101613', color: '#d6e2d9' },
];

/** Cut the Project Gutenberg license header/footer, keep the book. */
export function stripGutenbergHeader(text: string): string {
  let body = text;
  const start = body.indexOf('*** START OF');
  if (start >= 0) {
    const lineEnd = body.indexOf('\n', start);
    if (lineEnd >= 0) body = body.slice(lineEnd + 1);
  }
  const end = body.indexOf('*** END OF');
  if (end >= 0) body = body.slice(0, end);
  return body;
}

export function splitParagraphs(text: string): string[] {
  return text
    .replace(/\r\n?/g, '\n')
    .split(/\n{2,}/)
    .map((p) => p.replace(/\s+/g, ' ').trim())
    .filter((p) => p.length > 0);
}

/**
 * In-app reader for mirrored books: the text lives in DomainZ itself
 * (fetched from books/<id>.txt, downloaded at build time), rendered
 * with a comfortable reading view the student can personalize —
 * background theme and font size. If the text is unavailable (e.g.
 * local dev without a build-time fetch), it falls back to explaining
 * and linking out to the free publisher copy.
 */
export function mountBookReader(container: HTMLElement, book: BookItem, onClose: () => void): void {
  container.replaceChildren();
  let theme: ReaderTheme = READER_THEMES[0] as ReaderTheme;
  let fontSize = 18;

  const root = el('div', 'reader-shell');
  const head = el('div', 'reader-head');
  const backButton = document.createElement('button');
  backButton.type = 'button';
  backButton.className = 'button button--quiet';
  backButton.textContent = '← Library';
  backButton.addEventListener('click', onClose);
  head.append(
    backButton,
    el('h2', 'reader-title', book.title),
    el('p', 'feed-meta', `${book.author.name} • ${book.chapters} chapters`),
  );

  const controls = el('div', 'reader-controls');
  const themeButtons: HTMLButtonElement[] = [];
  for (const t of READER_THEMES) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'button button--quiet reader-theme-btn';
    button.textContent = t.label;
    button.dataset.theme = t.id;
    button.addEventListener('click', () => {
      theme = t;
      applyTheme();
    });
    themeButtons.push(button);
    controls.append(button);
  }
  const fontDown = document.createElement('button');
  fontDown.type = 'button';
  fontDown.className = 'button button--quiet';
  fontDown.textContent = 'A−';
  fontDown.setAttribute('aria-label', 'Decrease font size');
  fontDown.addEventListener('click', () => {
    fontSize = Math.max(14, fontSize - 2);
    applyTheme();
  });
  const fontUp = document.createElement('button');
  fontUp.type = 'button';
  fontUp.className = 'button button--quiet';
  fontUp.textContent = 'A+';
  fontUp.setAttribute('aria-label', 'Increase font size');
  fontUp.addEventListener('click', () => {
    fontSize = Math.min(28, fontSize + 2);
    applyTheme();
  });
  controls.append(fontDown, fontUp);

  const content = el('div', 'reader-content', 'Loading…');
  root.append(head, controls, content);

  function applyTheme(): void {
    root.style.background = theme.background;
    root.style.color = theme.color;
    content.style.fontSize = `${fontSize}px`;
    for (const button of themeButtons) {
      button.dataset.active = String(button.dataset.theme === theme.id);
    }
  }

  container.append(root);
  applyTheme();

  void fetch(`books/${book.id}.txt`)
    .then((response) => {
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return response.text();
    })
    .then((text) => {
      const paragraphs = splitParagraphs(stripGutenbergHeader(text));
      content.replaceChildren();
      if (paragraphs.length === 0) throw new Error('empty book text');
      for (const paragraph of paragraphs) content.append(el('p', undefined, paragraph));
    })
    .catch(() => {
      content.replaceChildren(
        el(
          'p',
          undefined,
          'This book is not stored here yet. You can read the same free copy at the publisher:',
        ),
      );
      for (const source of book.sources) {
        if (!source.url.startsWith('https://')) continue;
        const link = document.createElement('a');
        link.href = source.url;
        link.target = '_blank';
        link.rel = 'noreferrer noopener';
        link.textContent = `Read at publisher: ${source.title}`;
        content.append(link);
      }
    });
}

const COVER_GRADIENTS: Record<string, string> = {
  psychology: 'linear-gradient(135deg,#7c5cbf,#4a3a8a)',
  biology: 'linear-gradient(135deg,#2e9e62,#17613a)',
  science: 'linear-gradient(135deg,#2f7fd0,#174a7a)',
  mathematics: 'linear-gradient(135deg,#d06a2f,#8a3d17)',
  literature: 'linear-gradient(135deg,#b03a5b,#6e1f38)',
  history: 'linear-gradient(135deg,#8a6d2f,#57431a)',
  philosophy: 'linear-gradient(135deg,#3a6e6a,#1d4440)',
  economics: 'linear-gradient(135deg,#2f8a7a,#17594e)',
  sociology: 'linear-gradient(135deg,#5b7fd0,#2f4a8a)',
  civics: 'linear-gradient(135deg,#7a4a8a,#4a2b57)',
  'computer-science': 'linear-gradient(135deg,#333f52,#171e2b)',
};

function coverGradient(topic: string): string {
  return COVER_GRADIENTS[topic] ?? 'linear-gradient(135deg,#5a6d61,#33443a)';
}

function levelLabel(level: string): string {
  return level ? level.charAt(0).toUpperCase() + level.slice(1) : 'Student';
}

function credibilityChip(label: string): HTMLElement {
  const text = label === 'high' ? 'Sources: strong' : label === 'low' ? 'Sources: weak' : 'Sources: medium';
  return el('span', `feed-chip feed-chip--${label}`, text);
}

function formatDate(ms: number): string {
  try {
    return new Intl.DateTimeFormat('en-US', { day: 'numeric', month: 'short', year: 'numeric' }).format(new Date(ms));
  } catch {
    return '';
  }
}

function el(tag: string, className?: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}
