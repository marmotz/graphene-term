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

for (const [name, css] of [
  ['graphene-night', dark],
  ['graphene-day', light],
]) {
  test(`the colors are those of ${name}`, () => {
    const theme = colors(read(`../themes/${name}.toml`));
    const used = colors(css);
    assert.ok(used.size > 0);
    assert.deepEqual([...used].filter((color) => !theme.has(color)), []);
  });
}
