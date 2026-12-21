import { GlobalRegistrator } from '@happy-dom/global-registrator';
import { afterAll, afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { fallbackFeed, mountFeedPage, type RankedPostItem } from '../src/features/feed/feed-page';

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

    const savedFilter = [...root.querySelectorAll('button')].find((b) => b.textContent?.startsWith('★ Saved'));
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

  it('fallback feed keeps the viral-shallow post last', () => {
    const items = fallbackFeed();
    expect(items[items.length - 1]?.post.id).toBe('viral-shallow');
    expect(items[0]?.post.id).toBe('relevant-quiet');
  });
});
