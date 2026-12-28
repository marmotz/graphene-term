import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const read = (path) => readFileSync(join(site, path), 'utf8');
const css = read('src/styles/splash.css');
const starlight = (component) =>
  read(`node_modules/@astrojs/starlight/dist/components/${component}.astro`);

test('the site loads the style of the splash pages', () => {
  assert.match(read('astro.config.mjs'), /customCss: \[[^\]]*'\.\/src\/styles\/splash\.css'/);
});

test('narrow splash pages show the language and theme selectors', () => {
  assert.match(css, /@media \(max-width: 49\.999rem\)/);
  assert.match(css, /:root:not\(\[data-has-sidebar\]\) \.header \.right-group \{\s*display: flex;/);
  // Every rule is limited to the splash pages: the guide keeps its menu.
  const selectors = [...css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/^\s*([^@{}\n][^{}]*)\{/gm)];
  assert.ok(selectors.length > 0);
  for (const [, selector] of selectors) {
    assert.ok(selector.startsWith(':root:not([data-has-sidebar])'), selector);
  }
});

test('the header of Starlight still has what the style relies on', () => {
  const header = starlight('Header');
  for (const markup of [
    'class="header"',
    'right-group',
    'social-icons',
    '<ThemeSelect />',
    '<LanguageSelect />',
  ]) {
    assert.ok(header.includes(markup), markup);
  }
  assert.ok(starlight('Select').includes('<select'));
});
