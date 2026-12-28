import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  LANGS,
  convertPage,
  readIndex,
  releaseRef,
  rewriteLinks,
  rewriteUrl,
  route,
  sidebar,
  sync,
} from '../scripts/sync-docs.mjs';

const root = resolve(fileURLToPath(import.meta.url), '../../..');
const GITHUB = 'https://github.com/marmotz/graphene-term';

test('English is served from the root, the other languages from their folder', () => {
  assert.equal(route('en', 'README.md'), '/docs/');
  assert.equal(route('en', 'themes.md'), '/docs/themes/');
  assert.equal(route('fr', 'README.md'), '/fr/docs/');
  assert.equal(route('de', 'themes.md'), '/de/docs/themes/');
});

test('a link to a page of the guide becomes its route, with its anchor', () => {
  assert.equal(rewriteUrl('themes.md', 'en', 'v1.0.0'), '/docs/themes/');
  assert.equal(
    rewriteUrl('configuration.md#général', 'fr', 'v1.0.0'),
    '/fr/docs/configuration/#général',
  );
  assert.equal(rewriteUrl('../it/tmux.md', 'en', 'v1.0.0'), '/it/docs/tmux/');
});

test('a link out of the guide goes to the repository at the release tag', () => {
  assert.equal(
    rewriteUrl('../dev/development.md#tests', 'fr', 'v1.0.0'),
    `${GITHUB}/blob/v1.0.0/docs/dev/development.md#tests`,
  );
  assert.equal(rewriteUrl('../README.md', 'en', 'v1.0.0'), `${GITHUB}/blob/v1.0.0/docs/README.md`);
  assert.equal(rewriteUrl('../../themes/', 'en', 'v1.0.0'), `${GITHUB}/tree/v1.0.0/themes/`);
});

test('an address and an anchor of the page are left as they are', () => {
  for (const url of ['https://toml.io', 'mailto:a@example.com', '#install']) {
    assert.equal(rewriteUrl(url, 'en', 'v1.0.0'), url);
  }
});

test('the links of code blocks and code spans are not rewritten', () => {
  const markdown = [
    'See [`graphene ctl`](remote-control.md) and `[a](b.md)`, then [the',
    'themes](themes.md).',
    '```text',
    '[a](b.md)',
    '```',
    '  ~~~',
    '  [a](b.md)',
    '  ~~~',
  ].join('\n');
  assert.equal(
    rewriteLinks(markdown, 'en', 'v1.0.0'),
    markdown
      .replace('(remote-control.md)', '(/docs/remote-control/)')
      .replace('(themes.md)', '(/docs/themes/)'),
  );
});

test('a page gets its title from its heading and loses the line of languages', () => {
  const page = convertPage(
    '[Français](../fr/a.md) · [Deutsch](../de/a.md)\n\n> Note.\n\n# The `graphene` "guide"\n\nText.\n',
    'es',
    'v1.0.0',
  );
  assert.equal(page, '---\ntitle: "The graphene \\"guide\\""\n---\n\n> Note.\n\nText.\n');
});

test('a page without a top-level heading is refused', () => {
  assert.throws(() => convertPage('## Only\n', 'en', 'v1.0.0'), /no top-level heading/);
});

test('an index gives its sections, without the links of its introduction', () => {
  const index =
    '# Guide\n\nSee [a](c.md#x).\n\n## Start\n\n1. [A](a.md)\n2. [B](b.md)\n\n' +
    '## Next\n\n| [C](c.md) | [A](a.md) |\n\n## More\n\n- [Index](../README.md)\n';
  assert.deepEqual(readIndex(index), [
    { label: 'Start', pages: ['a.md', 'b.md'] },
    { label: 'Next', pages: ['c.md'] },
  ]);
});

test('the sidebar labels the groups in each language', () => {
  const indexes = Object.fromEntries(
    LANGS.map((lang) => [lang, `## Start ${lang}\n\n[A](a.md)\n`]),
  );
  assert.deepEqual(sidebar(indexes), [
    { slug: 'docs' },
    {
      label: 'Start en',
      translations: { fr: 'Start fr', es: 'Start es', de: 'Start de', it: 'Start it' },
      items: [{ slug: 'docs/a' }],
    },
  ]);
  indexes.it = '## Start\n\n[B](b.md)\n';
  assert.throws(() => sidebar(indexes), /docs\/it\/README\.md/);
});

test('the release tag is the version of the package', () => {
  assert.equal(releaseRef('[package]\nname = "graphene"\nversion = "1.2.3"\n'), 'v1.2.3');
  assert.throws(() => releaseRef('[package]\n'), /no version/);
});

test('the guide of the repository gives the pages of every language', (context) => {
  const site = mkdtempSync(join(tmpdir(), 'site-'));
  context.after(() => rmSync(site, { recursive: true, force: true }));
  sync(root, site);
  for (const lang of LANGS) {
    const docs = join(site, 'src/content/docs', lang === 'en' ? '' : lang, 'docs');
    for (const page of ['index.md', 'welcome.md', 'configuration.md']) {
      const content = readFileSync(join(docs, page), 'utf8');
      assert.match(content, /^---\ntitle: ".+"\n---\n/, `${lang}/${page}`);
      assert.doesNotMatch(content, /\]\((?!https?:)[^)\s]*\.md/, `${lang}/${page}`);
    }
  }
  for (const lang of ['es', 'de', 'it']) {
    const index = readFileSync(join(site, 'src/content/docs', lang, 'docs/index.md'), 'utf8');
    assert.match(index, /^> /m, `${lang}: the note on the translation is kept`);
  }
  const items = JSON.parse(readFileSync(join(site, 'src/generated/sidebar.json'), 'utf8'));
  assert.deepEqual(items[0], { slug: 'docs' });
  assert.ok(existsSync(join(site, 'public/favicon.svg')));
});
