import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';
import { LANGS } from '../scripts/sync-docs.mjs';
import { SCENES, THEMES, guideLink, screenshot } from '../src/landing.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const content = Object.fromEntries(
  LANGS.map((lang) => [
    lang,
    parse(readFileSync(join(site, 'src/content/landing', `${lang}.yaml`), 'utf8')),
  ]),
);

/** What must not differ between the languages: the anchors are translated. */
const shape = (lang) =>
  content[lang].features.map((feature) => [
    feature.id,
    feature.screenshot?.scene ?? null,
    feature.page.split('#')[0],
  ]);

test('the five files have the same entries', () => {
  for (const lang of LANGS) {
    assert.deepEqual(Object.keys(content[lang]), Object.keys(content.en), lang);
    assert.deepEqual(shape(lang), shape('en'), lang);
  }
});

test('the identifiers are unique and each page exists', () => {
  const ids = content.en.features.map((feature) => feature.id);
  assert.equal(new Set(ids).size, ids.length);
  for (const lang of LANGS) {
    for (const { page } of content[lang].features) {
      assert.ok(existsSync(join(site, '../docs', lang, page.split('#')[0])), `${lang} ${page}`);
    }
  }
});

test('the English captures of every scene exist', () => {
  for (const scene of SCENES) {
    for (const theme of THEMES) {
      const file = join(site, 'src/assets/screenshots/en', `${scene}-${theme}.png`);
      assert.ok(existsSync(file), file);
    }
  }
});

test('the themes block has its image and the same page in every language', () => {
  assert.ok(existsSync(join(site, 'src/assets/screenshots/themes.png')));
  for (const lang of LANGS) {
    assert.deepEqual(Object.keys(content[lang].themes), Object.keys(content.en.themes), lang);
    assert.equal(content[lang].themes.page, content.en.themes.page, lang);
    assert.ok(existsSync(join(site, '../docs', lang, content[lang].themes.page)), lang);
  }
});

test('every feature of the showcase has a capture', () => {
  for (const feature of content.en.features) {
    assert.ok(SCENES.includes(feature.screenshot?.scene), feature.id);
  }
});

test('a capture missing in a language is the English one', () => {
  const files = {
    '../assets/screenshots/en/palette-dark.png': 'en-dark',
    '../assets/screenshots/en/palette-light.png': 'en-light',
    '../assets/screenshots/fr/palette-dark.png': 'fr-dark',
  };
  assert.equal(screenshot(files, 'fr', 'palette', 'dark'), 'fr-dark');
  assert.equal(screenshot(files, 'fr', 'palette', 'light'), 'en-light');
  assert.equal(screenshot(files, 'de', 'palette', 'dark'), 'en-dark');
  assert.throws(() => screenshot(files, 'de', 'settings', 'dark'), /settings-dark\.png/);
});

test('a page of the guide leads to its route', () => {
  assert.equal(guideLink('en', 'README.md'), '/docs/');
  assert.equal(guideLink('en', 'themes.md'), '/docs/themes/');
  assert.equal(
    guideLink('fr', 'command-blocks.md#vue-structurée'),
    '/fr/docs/command-blocks/#vue-structurée',
  );
});
