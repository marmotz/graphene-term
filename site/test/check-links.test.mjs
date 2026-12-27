import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { checkLinks, parsePage } from '../scripts/check-links.mjs';

function site(context, pages) {
  const dist = mkdtempSync(join(tmpdir(), 'dist-'));
  context.after(() => rmSync(dist, { recursive: true, force: true }));
  for (const [file, html] of Object.entries(pages)) {
    mkdirSync(join(dist, dirname(file)), { recursive: true });
    writeFileSync(join(dist, file), html);
  }
  return dist;
}

test('a page gives its anchors and the links of its `a` elements only', () => {
  const { ids, links } = parsePage(
    '<h2 id="a">A</h2><a title="x > y" href="/b/?q=1&amp;r=2">B</a><link href="/style.css">' +
      '<script>const s = \'<a href="/no/">\';</script><!-- <a href="/no/"> --><pre>href="/no/"</pre>',
  );
  assert.deepEqual([...ids], ['a']);
  assert.deepEqual(links, ['/b/?q=1&r=2']);
});

test('links which lead somewhere are accepted', (context) => {
  const dist = site(context, {
    'index.html':
      '<a href="/docs/">d</a><a href="/docs">d</a><a href="docs/#%C3%A9t%C3%A9">d</a>' +
      '<a href="/file.txt">f</a><a href="https://example.com/no">e</a>' +
      '<a href="mailto:a@example.com">m</a><a href="#">top</a>',
    'docs/index.html': '<h2 id="été">É</h2><a href="#été">é</a><a href="../">home</a>',
    'file.txt': '',
  });
  assert.deepEqual(checkLinks(dist), []);
});

test('a missing page and a missing anchor are reported', (context) => {
  const dist = site(context, {
    'index.html': '<a href="/nowhere/">n</a><a href="/docs/#nothing">a</a><a href="#no">s</a>',
    'docs/index.html': '<h2 id="here">H</h2>',
  });
  assert.deepEqual(checkLinks(dist), [
    'index.html: missing page /nowhere/',
    'index.html: missing anchor /docs/#nothing',
    'index.html: missing anchor #no',
  ]);
});
