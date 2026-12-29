import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';
import { LANGS } from '../scripts/sync-docs.mjs';
import { SITE_NAME, shareTitle } from '../src/title.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');

const head = (title) => [
  { tag: 'title', content: title },
  { tag: 'meta', attrs: { property: 'og:title', content: 'Download' } },
];

test('the shared title is the one of the page', () => {
  const entries = head('Configuration | Graphene Term');
  shareTitle(entries);
  assert.equal(entries[0].content, 'Configuration | Graphene Term');
  assert.equal(entries[1].attrs.content, 'Configuration | Graphene Term');
});

test('the name of the site is not written twice', () => {
  const entries = head(`Download ${SITE_NAME} for Linux and macOS | ${SITE_NAME}`);
  shareTitle(entries);
  assert.equal(entries[0].content, 'Download Graphene Term for Linux and macOS');
  assert.equal(entries[1].attrs.content, 'Download Graphene Term for Linux and macOS');
});

test('the landing and download pages have a descriptive title in each language', () => {
  for (const page of ['landing', 'download']) {
    for (const lang of LANGS) {
      const file = join(site, 'src/content', page, `${lang}.yaml`);
      const { metaTitle } = parse(readFileSync(file, 'utf8'));
      assert.ok(metaTitle?.includes(SITE_NAME), `${page} ${lang}`);
      assert.ok(metaTitle.length >= 40 && metaTitle.length <= 60, `${page} ${lang} ${metaTitle.length}`);
    }
  }
});
