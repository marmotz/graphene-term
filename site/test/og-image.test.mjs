import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');

test('the preview image is a 1200x630 PNG', () => {
  const png = readFileSync(join(site, 'public/og-image.png'));
  assert.equal(png.subarray(1, 4).toString('latin1'), 'PNG');
  // The width and the height open the IHDR chunk, the first of the file.
  assert.deepEqual([png.readUInt32BE(16), png.readUInt32BE(20)], [1200, 630]);
});

test('every page declares the preview image with an absolute URL', () => {
  const config = readFileSync(join(site, 'astro.config.mjs'), 'utf8');
  assert.match(config, /const SITE = 'https:\/\/graphene\.marmotz\.dev';/);
  assert.match(config, /site: SITE,/);
  for (const [property, content] of [
    ['og:image', "new URL('og-image.png', SITE).href"],
    ['og:image:width', "'1200'"],
    ['og:image:height', "'630'"],
    ['og:image:alt', "'Graphene Term: your terminal, block by block.'"],
  ]) {
    assert.ok(
      config.includes(`property: '${property}', content: ${content}`),
      `${property} is missing or differs`,
    );
  }
});
