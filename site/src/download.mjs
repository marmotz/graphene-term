// What the download page computes, apart from its markup: which file of the release is
// which, and which ones suit the visitor. It runs at build time, in the browser and in
// node, so it imports nothing.

export const SYSTEMS = ['linux', 'macos'];

const ARCHITECTURES = { amd64: 'x86_64', x86_64: 'x86_64', arm64: 'aarch64', aarch64: 'aarch64' };

// In the order of the page. The names are those of scripts/package.sh and
// scripts/package-macos.sh.
const FORMATS = [
  { system: 'linux', kind: 'deb', name: /_(amd64|arm64)\.deb$/ },
  { system: 'linux', kind: 'rpm', name: /\.(x86_64|aarch64)\.rpm$/ },
  { system: 'linux', kind: 'appimage', name: /-(x86_64|aarch64)\.AppImage$/ },
  { system: 'linux', kind: 'tarball', name: /-(x86_64|aarch64)-linux-gnu\.tar\.gz$/ },
  { system: 'macos', kind: 'dmg', name: /-(x86_64|aarch64)-apple-darwin\.dmg$/ },
  { system: 'macos', kind: 'macosTarball', name: /-(x86_64|aarch64)-apple-darwin\.tar\.gz$/ },
];

// The most common processor of each system first.
const ORDER = { linux: ['x86_64', 'aarch64'], macos: ['aarch64', 'x86_64'] };

/** The formats proposed first on Linux: the others are for those who know them. */
const PROPOSED_ON_LINUX = ['deb', 'rpm', 'appimage'];

/**
 * The release `data`, as `gh release view --json tagName,assets` prints it, sorted by
 * system. A file of an unknown kind goes to `others`, so that every file is listed.
 */
export function readRelease(data) {
  const files = { linux: [], macos: [] };
  const others = [];
  let checksums;
  for (const { name, url, size } of data.assets) {
    if (name === 'SHA256SUMS') {
      checksums = { name, url, size };
      continue;
    }
    const format = FORMATS.find((candidate) => candidate.name.test(name));
    if (format === undefined) {
      others.push({ name, url, size });
      continue;
    }
    const arch = ARCHITECTURES[format.name.exec(name)[1]];
    files[format.system].push({ name, url, size, kind: format.kind, arch });
  }
  const rank = (system, file) =>
    FORMATS.findIndex((format) => format.kind === file.kind) * 10 + ORDER[system].indexOf(file.arch);
  for (const system of SYSTEMS) files[system].sort((a, b) => rank(system, a) - rank(system, b));
  return { tag: data.tagName, files, checksums, others };
}

/**
 * The files to put forward, one group per case the browser can tell apart: one per Linux
 * architecture, and one for macOS, whose architecture no browser gives reliably.
 */
export function proposals({ files }) {
  const linux = ORDER.linux.map((arch) => ({
    key: `linux-${arch}`,
    system: 'linux',
    files: files.linux.filter(
      (file) => file.arch === arch && PROPOSED_ON_LINUX.includes(file.kind),
    ),
  }));
  const macos = {
    key: 'macos',
    system: 'macos',
    files: files.macos.filter((file) => file.kind === 'dmg'),
  };
  return [...linux, macos].filter((proposal) => proposal.files.length > 0);
}

/**
 * The system and the processor of the visitor. `architecture` and `bitness` are the
 * client hints of Chromium, which freezes the processor written in `userAgent`.
 * `system` is null when no file suits it, `arch` when the browser does not tell.
 */
export function detect({ userAgent = '', maxTouchPoints = 0, architecture, bitness }) {
  // Phones and tablets also say Linux or Mac OS X; an iPad says it is a Mac.
  if (/Android|iPhone|iPad|iPod|CrOS/.test(userAgent)) return { system: null, arch: null };
  if (/Macintosh|Mac OS X/.test(userAgent)) {
    return { system: maxTouchPoints > 1 ? null : 'macos', arch: null };
  }
  if (!/Linux/.test(userAgent)) return { system: null, arch: null };
  return { system: 'linux', arch: processor(userAgent, architecture, bitness) };
}

function processor(userAgent, architecture, bitness) {
  if (architecture) {
    if (bitness === '32') return 'other';
    return { x86: 'x86_64', arm: 'aarch64' }[architecture] ?? 'other';
  }
  if (/x86_64|x86-64|amd64/.test(userAgent)) return 'x86_64';
  if (/aarch64|arm64/.test(userAgent)) return 'aarch64';
  if (/i[3-6]86|armv\d/.test(userAgent)) return 'other';
  return null;
}

/**
 * What to show among the proposals `keys` to a visitor: the key of one of them,
 * `'unsupported'` when the system is known but not its processor, or null.
 */
export function choose(keys, { system, arch }) {
  if (system === null) return null;
  // Most computers: the choice when the browser says nothing about the processor.
  const key = system === 'macos' ? 'macos' : `linux-${arch ?? 'x86_64'}`;
  if (keys.includes(key)) return key;
  return keys.some((candidate) => candidate.startsWith(system)) ? 'unsupported' : null;
}
