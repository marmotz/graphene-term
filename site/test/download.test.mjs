import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { parse } from 'yaml';
import { writeReleaseData } from '../scripts/release-data.mjs';
import { LANGS } from '../scripts/sync-docs.mjs';
import { choose, detect, proposals, readRelease } from '../src/download.mjs';
import { downloadLink } from '../src/landing.mjs';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');

// The files of the release v0.9.0.
const NAMES = [
  'graphene-term-0.9.0-1.x86_64.rpm',
  'graphene-term_0.9.0_amd64.deb',
  'graphene-v0.9.0-aarch64-apple-darwin.dmg',
  'graphene-v0.9.0-aarch64-apple-darwin.tar.gz',
  'graphene-v0.9.0-x86_64-apple-darwin.dmg',
  'graphene-v0.9.0-x86_64-apple-darwin.tar.gz',
  'graphene-v0.9.0-x86_64-linux-gnu.tar.gz',
  'graphene-v0.9.0-x86_64.AppImage',
  'SHA256SUMS',
];
const asset = (name) => ({ name, url: `https://example.test/${name}`, size: 1 });
const release = (names = NAMES) => readRelease({ tagName: 'v0.9.0', assets: names.map(asset) });
const summary = (files) => files.map((file) => `${file.kind} ${file.arch}`);

test('every file of a release is recognised and listed', () => {
  const { tag, files, checksums, others } = release();
  assert.equal(tag, 'v0.9.0');
  assert.deepEqual(summary(files.linux), [
    'deb x86_64',
    'rpm x86_64',
    'appimage x86_64',
    'tarball x86_64',
  ]);
  assert.deepEqual(summary(files.macos), [
    'dmg aarch64',
    'dmg x86_64',
    'macosTarball aarch64',
    'macosTarball x86_64',
  ]);
  assert.equal(checksums.name, 'SHA256SUMS');
  assert.deepEqual(others, []);
});

test('ARM packages for Linux are recognised, an unknown file is still listed', () => {
  const { files, others } = release([
    'graphene-term_1.0.0_arm64.deb',
    'graphene-term-1.0.0-1.aarch64.rpm',
    'graphene-v1.0.0-aarch64.AppImage',
    'graphene-v1.0.0-aarch64-linux-gnu.tar.gz',
    'something-else.zip',
  ]);
  assert.deepEqual(summary(files.linux), [
    'deb aarch64',
    'rpm aarch64',
    'appimage aarch64',
    'tarball aarch64',
  ]);
  assert.deepEqual(
    others.map((file) => file.name),
    ['something-else.zip'],
  );
});

test('the files put forward are the packages on Linux and the disk images on macOS', () => {
  assert.deepEqual(
    proposals(release()).map(({ key, files }) => [key, summary(files)]),
    [
      ['linux-x86_64', ['deb x86_64', 'rpm x86_64', 'appimage x86_64']],
      ['macos', ['dmg aarch64', 'dmg x86_64']],
    ],
  );
});

const LINUX = 'Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36';
const MAC = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15';

test('the system and the processor come from the browser', () => {
  const cases = [
    [{ userAgent: LINUX }, 'linux', 'x86_64'],
    [{ userAgent: LINUX, architecture: 'arm', bitness: '64' }, 'linux', 'aarch64'],
    [{ userAgent: LINUX, architecture: 'x86', bitness: '32' }, 'linux', 'other'],
    [{ userAgent: 'Mozilla/5.0 (X11; Linux aarch64; rv:140.0)' }, 'linux', 'aarch64'],
    [{ userAgent: 'Mozilla/5.0 (X11; Linux i686)' }, 'linux', 'other'],
    [{ userAgent: 'Mozilla/5.0 (X11; Linux)' }, 'linux', null],
    [{ userAgent: MAC, architecture: 'arm' }, 'macos', null],
    [{ userAgent: MAC, maxTouchPoints: 5 }, null, null],
    [{ userAgent: 'Mozilla/5.0 (Linux; Android 16) Mobile' }, null, null],
    [{ userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X)' }, null, null],
    [{ userAgent: 'Mozilla/5.0 (X11; CrOS x86_64)' }, null, null],
    [{ userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' }, null, null],
    [{}, null, null],
  ];
  for (const [visitor, system, arch] of cases) {
    assert.deepEqual(detect(visitor), { system, arch }, JSON.stringify(visitor));
  }
});

test('the proposal follows the system, and says when the processor has no package', () => {
  const keys = proposals(release()).map((proposal) => proposal.key);
  assert.equal(choose(keys, { system: 'linux', arch: 'x86_64' }), 'linux-x86_64');
  assert.equal(choose(keys, { system: 'linux', arch: null }), 'linux-x86_64');
  assert.equal(choose(keys, { system: 'linux', arch: 'aarch64' }), 'unsupported');
  assert.equal(choose(keys, { system: 'macos', arch: null }), 'macos');
  assert.equal(choose(keys, { system: null, arch: null }), null);
  assert.equal(choose(['linux-x86_64'], { system: 'macos', arch: null }), null);
});

function output(context) {
  const folder = mkdtempSync(join(tmpdir(), 'release-'));
  context.after(() => rmSync(folder, { recursive: true, force: true }));
  return join(folder, 'data/release.json');
}

test('the release data keeps what the page reads', (context) => {
  const file = output(context);
  const calls = [];
  const run = (args) => {
    calls.push(args);
    return JSON.stringify({ tagName: 'v0.9.0', assets: [{ ...asset(NAMES[0]), id: 'x' }] });
  };
  writeReleaseData(file, undefined, run);
  writeReleaseData(file, 'v0.9.0', run);
  assert.deepEqual(calls[0].slice(0, 3), ['release', 'view', '--repo']);
  assert.deepEqual(calls[1].slice(0, 3), ['release', 'view', 'v0.9.0']);
  assert.ok(calls[0].includes('marmotz/graphene-term'));
  assert.deepEqual(JSON.parse(readFileSync(file, 'utf8')), {
    tagName: 'v0.9.0',
    assets: [asset(NAMES[0])],
  });
});

test('a failure leaves no release data', (context) => {
  const file = output(context);
  writeReleaseData(file, undefined, () =>
    JSON.stringify({ tagName: 'v0.9.0', assets: [asset(NAMES[0])] }),
  );
  writeFileSync(file, 'old');
  assert.throws(() => writeReleaseData(file, undefined, () => '{"tagName":"v1","assets":[]}'));
  assert.equal(existsSync(file), false);
});

const content = Object.fromEntries(
  LANGS.map((lang) => [
    lang,
    parse(readFileSync(join(site, 'src/content/download', `${lang}.yaml`), 'utf8')),
  ]),
);

const keys = (value) =>
  typeof value === 'object'
    ? Object.entries(value).map(([key, child]) => [key, keys(child)])
    : null;

test('the five files have the same entries, and their pages exist', () => {
  for (const lang of LANGS) {
    assert.deepEqual(keys(content[lang]), keys(content.en), lang);
    for (const name of ['buildPage', 'macLaunchPage']) {
      const page = content[lang][name].split('#')[0];
      assert.ok(existsSync(join(site, '../docs', lang, page)), `${lang} ${page}`);
    }
  }
});

test('the download page of each language', () => {
  assert.equal(downloadLink('en'), '/download/');
  assert.equal(downloadLink('fr'), '/fr/download/');
});
