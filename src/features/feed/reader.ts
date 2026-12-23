/**
 * In-app book reader for mirrored public-domain texts.
 *
 * Texts are downloaded at build time by scripts/fetch-free-books.mjs
 * into books/<id>.txt and served same-origin — students read inside
 * DomainZ with a personalized view (background theme + font size)
 * instead of leaving for an external site. Books that are free to
 * read but not ours to copy keep publisher links on their cards.
 */

import type { BookItem } from './feed-page';

function el(tag: string, className?: string, text?: string): HTMLElement {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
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
    .filter((p) => p.length > 0 && !p.startsWith('[Illustration'));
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

  const toc = el('div', 'reader-toc');
  toc.hidden = true;
  const content = el('div', 'reader-content', 'Loading…');
  const POS_KEY = `domainz.reader.pos.${book.id}`;
  content.addEventListener('scroll', () => {
    try {
      globalThis.localStorage?.setItem(POS_KEY, String(content.scrollTop));
    } catch {
      /* storage unavailable: position just won't persist */
    }
  });
  root.append(head, controls, toc, content);

  function applyTheme(): void {
    root.style.background = theme.background;
    root.style.color = theme.color;
    content.style.fontSize = `${fontSize}px`;
    for (const button of themeButtons) {
      button.dataset.active = String(button.dataset.theme === theme.id);
      button.setAttribute('aria-pressed', String(button.dataset.theme === theme.id));
    }
  }

  container.append(root);
  applyTheme();

  void fetch(`${import.meta.env.BASE_URL}books/${encodeURIComponent(book.id)}.txt`)
    .then((response) => {
      if (!response.ok) throw new Error(`HTTP ${response.status}`);
      return response.text();
    })
    .then((text) => {
      const paragraphs = splitParagraphs(stripGutenbergHeader(text));
      content.replaceChildren();
      if (paragraphs.length === 0) throw new Error('empty book text');
      const paragraphEls = paragraphs.map((paragraph) => {
        const node = el('p', undefined, paragraph);
        content.append(node);
        return node;
      });
      // Table of contents from chapter/part headings in the text.
      toc.replaceChildren(el('span', 'feed-meta', 'Chapters:'));
      let tocCount = 0;
      paragraphEls.forEach((node, index) => {
        const text = paragraphs[index] ?? '';
        if (tocCount >= 80 || text.length > 120) return;
        if (!/^(chapter|book|part|letter)\b/i.test(text)) return;
        tocCount += 1;
        const button = document.createElement('button');
        button.type = 'button';
        button.className = 'button button--quiet';
        button.textContent = text.length > 42 ? `${text.slice(0, 42)}…` : text;
        button.addEventListener('click', () => {
          try {
            node.scrollIntoView({ block: 'start' });
          } catch {
            content.scrollTop = node.offsetTop;
          }
        });
        toc.append(button);
      });
      toc.hidden = tocCount === 0;
      try {
        const savedPos = Number(globalThis.localStorage?.getItem(POS_KEY) ?? '');
        if (Number.isFinite(savedPos) && savedPos > 0) content.scrollTop = savedPos;
      } catch {
        /* ignore: start at the top */
      }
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

