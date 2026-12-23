import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import {
  fallbackFeed,
  mountBookReader,
  mountFeedPage,
  splitParagraphs,
  stripGutenbergHeader,
  type BookItem,
  type RankedPostItem,
} from '../src/features/feed/feed-page';

beforeAll(() => {
  GlobalRegistrator.register();
});

afterAll(() => {
  GlobalRegistrator.unregister();
});

afterEach(() => {
  vi.unstubAllGlobals();
  document.body.innerHTML = '';
  try {
    globalThis.localStorage?.clear();
  } catch {
    /* ignore */
  }
});

function fakeRankedPost(id: string, title: string, score: number): RankedPostItem {
  return {
    post: {
      id,
      author: { id: `a-${id}`, name: 'Budi', is_new_creator: false },
      title,
      body: 'Isi yang berguna.',
      topics: ['rust'],
      content_type: 'tutorial',
      published_at_ms: Date.UTC(2026, 11, 1),
      sources: [{ title: 'Dokumentasi', url: 'https://example.org/doc' }],
    },
    score,
    adjusted_score: score,
    signals: {
      relevance: 0.9, quality: 0.9, freshness: 0.8, learning_value: 0.9,
      credibility: 0.85, feedback: 0.5, penalty: 0,
    },
    explanation: {
      reasons: ['Matches your interest in rust'],
      cautions: [],
      credibility_label: 'high',
      cold_start: false,
    },
  };
}

const tick = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

describe('feed page', () => {
  it('renders ranked posts from the Rust API with explanations', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(
          JSON.stringify({
            engine: 'rust-weighted-v1',
            cold_start: false,
            items: [fakeRankedPost('p1', 'Post Relevan', 0.9), fakeRankedPost('p2', 'Post Viral', 0.3)],
            metrics: {},
          }),
          { status: 200, headers: { 'Content-Type': 'application/json' } },
        ),
      ),
    );
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const text = root.textContent ?? '';
    expect(text).toContain('Post Relevan');
    expect(text).toContain('Matches your interest in rust');
    expect(text.indexOf('Post Relevan')).toBeLessThan(text.indexOf('Post Viral'));
  });

  it('falls back to the offline demo (relevant first, viral last) without a backend', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const text = root.textContent ?? '';
    expect(text).toContain('How memory actually works');
    expect(text.indexOf('How memory actually works')).toBeLessThan(
      text.indexOf('SHOCKING!!!'),
    );
  });

  it('hide button removes the card (explicit feedback)', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const hide = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Not interested');
    expect(hide).toBeTruthy();
    hide?.dispatchEvent(new Event('click', { bubbles: true }));
    expect(root.textContent ?? '').not.toContain('How memory actually works');
  });

  it('save book persists and the Saved filter shows only saved books', async () => {
    const book = (id: string, title: string) => ({
      book: {
        id, title,
        author: { id: 'openstax', name: 'OpenStax (Rice University)', is_new_creator: false },
        description: 'Free textbook.', topics: ['psychology'], chapters: 14,
        sources: [{ title: 'OpenStax', url: 'https://openstax.org/details/books/psychology-2e' }],
        published_at_ms: Date.UTC(2026, 0, 1),
      },
      score: 0.9,
      signals: { relevance: 0.9, quality: 0.9, freshness: 0.5, learning_value: 0.95, credibility: 0.9, feedback: 0.5, penalty: 0 },
      explanation: { reasons: [], cautions: [], credibility_label: 'high', cold_start: false },
    });
    vi.stubGlobal(
      'fetch',
      vi.fn(async (url: string) =>
        url.includes('/api/books')
          ? new Response(JSON.stringify({ items: [book('b1', 'Psychology 2e'), book('b2', 'Biology 2e')] }), { status: 200 })
          : new Response(JSON.stringify({ items: [] }), { status: 200 }),
      ),
    );
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const booksTab = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Books');
    booksTab?.dispatchEvent(new Event('click', { bubbles: true }));
    expect(root.textContent ?? '').toContain('Psychology 2e');

    const save = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Save book');
    expect(save).toBeTruthy();
    save?.dispatchEvent(new Event('click', { bubbles: true }));

    const savedFilter = [...root.querySelectorAll('button')].find((b) => b.textContent?.startsWith('★ Saved ('));
    savedFilter?.dispatchEvent(new Event('click', { bubbles: true }));
    const text = root.textContent ?? '';
    expect(text).toContain('Psychology 2e');
    expect(text).not.toContain('Biology 2e');
    expect(text).toContain('Read free');
  });

  it('book search filters by title without losing the input', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const booksTab = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Books');
    booksTab?.dispatchEvent(new Event('click', { bubbles: true }));

    const search = root.querySelector<HTMLInputElement>('input[data-book-search]');
    expect(search).toBeTruthy();
    search!.value = 'feynman';
    search!.dispatchEvent(new Event('input', { bubbles: true }));

    const text = root.textContent ?? '';
    expect(text).toContain('The Feynman Lectures on Physics');
    expect(text).not.toContain('Psychology 2e');
    // Input survived the re-render (same element, value intact).
    expect(root.querySelector<HTMLInputElement>('input[data-book-search]') === search).toBe(true);
  });

  it('in-app reader renders mirrored text with theme and font controls', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn().mockResolvedValue(
        new Response(
          'Project Gutenberg license junk\n*** START OF THE PROJECT GUTENBERG EBOOK X ***\n\nFirst paragraph of the book.\n\nCHAPTER 1\n\nSecond paragraph\ncontinues here.\n\n*** END OF THE PROJECT GUTENBERG EBOOK X ***\nlicense tail',
          { status: 200 },
        ),
      ),
    );
    const book: BookItem = {
      id: 'book-pride',
      title: 'Pride and Prejudice',
      author: { id: 'gutenberg', name: 'Jane Austen — Project Gutenberg', is_new_creator: false },
      description: 'Classic.',
      topics: ['literature'],
      level: 'student',
      chapters: 61,
      sources: [{ title: 'Project Gutenberg', url: 'https://www.gutenberg.org/ebooks/1342' }],
      published_at_ms: Date.UTC(2020, 0, 1),
    };
    const container = document.createElement('div');
    document.body.append(container);
    let closed = false;
    mountBookReader(container, book, () => {
      closed = true;
    });
    await tick();
    await tick();

    const text = container.textContent ?? '';
    expect(text).toContain('First paragraph of the book.');
    expect(text).toContain('Second paragraph continues here.');
    expect(text).not.toContain('license junk');
    expect(text).toContain('CHAPTER 1');

    const sepia = [...container.querySelectorAll('button')].find((b) => b.textContent === 'Sepia');
    sepia?.dispatchEvent(new Event('click', { bubbles: true }));
    expect(sepia?.dataset.active).toBe('true');

    const fontUp = [...container.querySelectorAll('button')].find((b) => b.textContent === 'A+');
    fontUp?.dispatchEvent(new Event('click', { bubbles: true }));
    const content = container.querySelector<HTMLElement>('.reader-content');
    expect(content?.style.fontSize).toBe('20px');

    // Scroll position persists per book.
    content!.scrollTop = 120;
    content!.dispatchEvent(new Event('scroll'));
    expect(globalThis.localStorage?.getItem('domainz.reader.pos.book-pride')).toBe('120');

    const back = [...container.querySelectorAll('button')].find((b) => b.textContent?.includes('Library'));
    back?.dispatchEvent(new Event('click', { bubbles: true }));
    expect(closed).toBe(true);

    expect(splitParagraphs(' a \n\n b\n c ')).toEqual(['a', 'b c']);
    expect(splitParagraphs('[Illustration: a cat]\n\nReal text.')).toEqual(['Real text.']);
    expect(stripGutenbergHeader('x\n*** START OF Y ***\nbody')).toContain('body');
  });

  it('feed search filters posts and the how-it-works box is shown', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    expect(root.textContent ?? '').toContain('How we pick your material');

    const search = root.querySelector<HTMLInputElement>('input[data-feed-search]');
    expect(search).toBeTruthy();
    search!.value = 'memory';
    search!.dispatchEvent(new Event('input', { bubbles: true }));

    const text = root.textContent ?? '';
    expect(text).toContain('How memory actually works');
    expect(text).not.toContain('Photosynthesis explained');
  });

  it('saved posts filter shows only saved posts', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    const save = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Save');
    save?.dispatchEvent(new Event('click', { bubbles: true }));

    const savedChip = [...root.querySelectorAll('button')].find((b) =>
      b.textContent?.startsWith('★ Saved posts'),
    );
    expect(savedChip).toBeTruthy();
    savedChip?.dispatchEvent(new Event('click', { bubbles: true }));

    const text = root.textContent ?? '';
    expect(text).toContain('How memory actually works');
    expect(text).not.toContain('Photosynthesis explained');
  });

  it('saved count excludes hidden posts (no phantom count)', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    const root = document.createElement('div');
    document.body.append(root);
    mountFeedPage(root);
    await tick();
    await tick();

    // Save the first post, then hide it: the Saved chip must not claim
    // a saved post that the saved view cannot show.
    const save = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Save');
    save?.dispatchEvent(new Event('click', { bubbles: true }));
    const hide = [...root.querySelectorAll('button')].find((b) => b.textContent === 'Not interested');
    hide?.dispatchEvent(new Event('click', { bubbles: true }));

    const chip = [...root.querySelectorAll('button')].find((b) =>
      b.textContent?.startsWith('★ Saved posts'),
    );
    expect(chip?.textContent).toContain('(0)');

    chip?.dispatchEvent(new Event('click', { bubbles: true }));
    expect(root.textContent ?? '').toContain('No saved posts to show here');
  });

  it('fallback feed keeps the viral-shallow post last', () => {
    const items = fallbackFeed();
    expect(items[items.length - 1]?.post.id).toBe('viral-shallow');
    expect(items[0]?.post.id).toBe('relevant-quiet');
  });
});
