import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(site, path), 'utf8');
const colors = (text) => new Set(text.match(/#[0-9a-f]{6}\b/g));

const [dark, light] = read('src/styles/theme.css').split(":root[data-theme='light']");

test('the site loads the colors of the themes', () => {
  assert.match(read('astro.config.mjs'), /customCss: \[[^\]]*'\.\/src\/styles\/theme\.css'/);
});

// The gradient of the site, the only colors which no theme has.
const brand = (css) => [...css.matchAll(/--brand(?:-2)?: (#[0-9a-f]{6});/g)].map((m) => m[1]);

for (const [name, css, gradient] of [
  ['graphene-night', dark, ['#22d3ee', '#3b82f6']],
  ['graphene-day', light, ['#0891b2', '#1d4ed8']],
]) {
  test(`the colors are those of ${name}, apart from the gradient`, () => {
    assert.deepEqual(brand(css), gradient);
    const theme = colors(read(`../themes/${name}.toml`));
    const used = colors(css);
    assert.ok(used.size > gradient.length);
    assert.deepEqual(
      [...used].filter((color) => !theme.has(color) && !gradient.includes(color)),
      [],
    );
  });
}
