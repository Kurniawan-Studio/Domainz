#!/usr/bin/env node
/**
 * Mirror public-domain book texts into `public/books/` at build time.
 *
 * Only Project Gutenberg texts are mirrored — they are in the public
 * domain, so hosting the full text inside DomainZ is legal. Books that
 * are merely free *to read* (OpenStax, Caltech, …) are NOT copied; the
 * app links to their publishers instead.
 *
 * Failures are non-fatal: a failed download is logged and skipped, and
 * the in-app reader falls back to the publisher link. This keeps local
 * and offline builds green while Vercel (which has network at build
 * time) produces a fully readable library.
 */

import { mkdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const OUT_DIR = join(dirname(fileURLToPath(import.meta.url)), '..', 'public', 'books');
const MAX_BYTES = 8 * 1024 * 1024;
const TIMEOUT_MS = 30_000;

// Mirrored titles: book id (matches the Rust demo catalog), Gutenberg ID.
const BOOKS = [
  ['book-pride', 1342],
  ['book-frankenstein', 84],
  ['book-alice', 11],
  ['book-sherlock', 1661],
  ['book-jane-eyre', 1260],
  ['book-great-expectations', 1400],
  ['book-meditations', 2680],
  ['book-art-of-war', 132],
  ['book-walden', 205],
  ['book-huckleberry-finn', 76],
  ['book-treasure-island', 120],
  ['book-christmas-carol', 46],
  ['book-time-machine', 35],
  ['book-secret-garden', 113],
  ['book-g345', 345],
  ['book-g64317', 64317],
  ['book-g1184', 1184],
  ['book-g135', 135],
  ['book-g1727', 1727],
  ['book-g2554', 2554],
  ['book-g2701', 2701],
  ['book-g98', 98],
  ['book-g236', 236],
  ['book-g74', 74],
  ['book-g16', 16],
  ['book-g174', 174],
];

async function download(id, gutenbergId) {
  // Gutenberg's file naming varies by age/encoding: try the plain-text
  // variants, then the cache copy. First HTTP 200 wins.
  const candidates = [
    `https://www.gutenberg.org/files/${gutenbergId}/${gutenbergId}-0.txt`,
    `https://www.gutenberg.org/files/${gutenbergId}/${gutenbergId}-8.txt`,
    `https://www.gutenberg.org/cache/epub/${gutenbergId}/pg${gutenbergId}.txt`,
  ];
  let response = null;
  for (const url of candidates) {
    response = await fetch(url, {
      signal: AbortSignal.timeout(TIMEOUT_MS),
      headers: { 'User-Agent': 'DomainZ library builder (public-domain mirror)' },
    });
    if (response.ok) break;
  }
  if (!response?.ok) throw new Error(`HTTP ${response?.status ?? 'no response'}`);
  const declared = Number(response.headers.get('content-length') ?? 0);
  if (declared > MAX_BYTES) throw new Error(`declared size ${declared} exceeds limit`);
  const text = await response.text();
  if (text.length === 0 || text.length > MAX_BYTES) {
    throw new Error(`unexpected size ${text.length}`);
  }
  // Integrity: if the file carries a Gutenberg start marker with an
  // ebook number, it MUST be the book we asked for — a wrong catalog ID
  // must never silently mirror the wrong book into the library.
  const marker = text.match(/\*\*\* START OF (?:THE |THIS )?PROJECT GUTENBERG EBOOK(?:\s+(\d+))?/i);
  if (marker?.[1] && Number(marker[1]) !== gutenbergId) {
    throw new Error(`wrong ebook in file: marker says ${marker[1]}, expected ${gutenbergId}`);
  }
  if (!marker && !text.includes('Project Gutenberg')) {
    throw new Error('does not look like a Gutenberg text');
  }
  await writeFile(join(OUT_DIR, `${id}.txt`), text, 'utf8');
  return { id, gutenbergId, file: `${id}.txt`, chars: text.length };
}

await mkdir(OUT_DIR, { recursive: true });
const mirrored = [];
for (const [id, gutenbergId] of BOOKS) {
  try {
    const entry = await download(id, gutenbergId);
    mirrored.push(entry);
    console.log(`[books] mirrored ${id} (${entry.chars} chars)`);
  } catch (error) {
    console.warn(`[books] skipped ${id}: ${error.message}`);
  }
}

await writeFile(
  join(OUT_DIR, 'manifest.json'),
  JSON.stringify({ source: 'Project Gutenberg (public domain)', books: mirrored }, null, 2),
  'utf8',
);
console.log(`[books] done: ${mirrored.length}/${BOOKS.length} texts mirrored into public/books/`);
