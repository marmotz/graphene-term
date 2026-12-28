// Writes src/data/release.json, the files of a published release the download page lists.
// Run it before the build, with the GitHub CLI signed in (or GH_TOKEN set):
//
//   npm run release-data            # the latest release
//   npm run release-data -- v1.2.3  # that one
//
// Without the file, the page links to the releases page of GitHub.
import { execFileSync } from 'node:child_process';
import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { REPOSITORY } from './sync-docs.mjs';

const gh = (args) => execFileSync('gh', args, { encoding: 'utf8' });

/**
 * Writes to `output` the files of the release `tag`, the latest one without it. A failure
 * leaves no file: an older one would list the files of another release.
 */
export function writeReleaseData(output, tag, run = gh) {
  rmSync(output, { force: true });
  const repository = new URL(REPOSITORY).pathname.slice(1);
  const view = ['release', 'view', ...(tag === undefined ? [] : [tag])];
  const { tagName, assets } = JSON.parse(
    run([...view, '--repo', repository, '--json', 'tagName,assets']),
  );
  if (!tagName || !assets?.length) throw new Error('the release has no tag or no file');
  const data = { tagName, assets: assets.map(({ name, url, size }) => ({ name, url, size })) };
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, `${JSON.stringify(data, null, 2)}\n`);
  return data;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const site = join(dirname(fileURLToPath(import.meta.url)), '..');
  const { tagName, assets } = writeReleaseData(
    resolve(site, 'src/data/release.json'),
    process.argv[2],
  );
  console.log(`${assets.length} files of ${tagName} written to src/data/release.json`);
}
