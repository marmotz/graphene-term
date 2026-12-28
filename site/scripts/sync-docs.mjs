// Writes the Starlight pages of the user guide from docs/<lang>/, which stays the only
// source: GitHub and the application read it as it is. The copies are ignored by Git.
import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, posix, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

export const LANGS = ['en', 'fr', 'es', 'de', 'it'];
export const REPOSITORY = 'https://github.com/marmotz/graphene-term';

const INDEX = 'README.md';
const FENCE = /^\s*(```|~~~)/;
const LANGUAGE_LINE = /^\[[^\]]+\]\(\.\.\/\w\w\/[^)]+\)(\s*·\s*\[[^\]]+\]\(\.\.\/\w\w\/[^)]+\))*\s*$/;

/** The route of the page `file` of the guide in `lang`, English being at the root. */
export function route(lang, file) {
  const prefix = lang === 'en' ? '' : `/${lang}`;
  const page = file === INDEX ? '' : `${file.replace(/\.md$/, '')}/`;
  return `${prefix}/docs/${page}`;
}

/** Calls `transform` on each part of `markdown` which is not in a fenced code block. */
function outsideFences(markdown, transform) {
  const parts = [];
  let text = [];
  let fence = null;
  const flush = () => {
    if (text.length > 0) parts.push(transform(text.join('\n')));
    text = [];
  };
  for (const line of markdown.split('\n')) {
    const mark = FENCE.exec(line)?.[1];
    if (fence === null && mark === undefined) {
      text.push(line);
      continue;
    }
    flush();
    parts.push(line);
    if (fence === null) fence = mark;
    else if (mark === fence) fence = null;
  }
  flush();
  return parts.join('\n');
}

/** The address on the site of the link `url` of a page of the guide in `lang`. */
export function rewriteUrl(url, lang, ref) {
  if (url.startsWith('#') || /^[a-z][a-z0-9+.-]*:/i.test(url)) return url;
  const [path, anchor] = url.split('#');
  const target = posix.join('docs', lang, path);
  const suffix = anchor === undefined ? '' : `#${anchor}`;
  const page = /^docs\/([a-z]{2})\/([^/]+\.md)$/.exec(target);
  if (page && LANGS.includes(page[1])) return `${route(page[1], page[2])}${suffix}`;
  const kind = path.endsWith('/') ? 'tree' : 'blob';
  return `${REPOSITORY}/${kind}/${ref}/${target}${suffix}`;
}

/** `markdown` with each link rewritten, the code left as it is. */
export function rewriteLinks(markdown, lang, ref) {
  return outsideFences(markdown, (text) =>
    text.replace(/(`+)(?:(?!\1)[\s\S])*?\1|\]\(([^)\s]+)\)/g, (match, _ticks, url) =>
      url === undefined ? match : `](${rewriteUrl(url, lang, ref)})`,
    ),
  );
}

/** The text of a heading, without the Markdown marks. */
function plainText(heading) {
  return heading
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/[`*]/g, '')
    .trim();
}

/** The page of the guide `markdown` in `lang`, as Starlight reads it. */
export function convertPage(markdown, lang, ref) {
  const lines = markdown.split('\n');
  if (LANGUAGE_LINE.test(lines[0])) lines.shift();
  const heading = lines.findIndex((line) => line.startsWith('# '));
  if (heading === -1) throw new Error('no top-level heading');
  const title = plainText(lines[heading].slice(2));
  lines.splice(heading, 1);
  const body = lines.join('\n').replace(/\n{3,}/g, '\n\n').replace(/^\n+/, '');
  return `---\ntitle: ${JSON.stringify(title)}\n---\n\n${rewriteLinks(body, lang, ref)}`;
}

/**
 * The sections of an index: each `##` heading with the pages it links, in order. The
 * introduction, before the first one, is not part of the navigation.
 */
export function readIndex(markdown) {
  const sections = [];
  for (const line of markdown.split('\n')) {
    if (line.startsWith('## ')) {
      sections.push({ label: plainText(line.slice(3)), pages: [] });
      continue;
    }
    if (sections.length === 0) continue;
    for (const [, file] of line.matchAll(/\]\(([a-z0-9-]+\.md)(?:#[^)]*)?\)/g)) {
      const listed = sections.some((section) => section.pages.includes(file));
      if (!listed) sections.at(-1).pages.push(file);
    }
  }
  return sections.filter((section) => section.pages.length > 0);
}

/**
 * The sidebar of Starlight, from the index of each language: the index page, then one
 * group per section. The labels of the pages are their titles.
 */
export function sidebar(indexes) {
  const sections = Object.fromEntries(LANGS.map((lang) => [lang, readIndex(indexes[lang])]));
  const shape = (lang) => JSON.stringify(sections[lang].map((section) => section.pages));
  for (const lang of LANGS) {
    if (shape(lang) !== shape('en')) {
      throw new Error(`docs/${lang}/${INDEX} does not list the same pages as the English one`);
    }
  }
  const slug = (file) => `docs/${file.replace(/\.md$/, '')}`;
  return [
    { slug: 'docs' },
    ...sections.en.map((section, index) => ({
      label: section.label,
      translations: Object.fromEntries(
        LANGS.filter((lang) => lang !== 'en').map((lang) => [lang, sections[lang][index].label]),
      ),
      items: section.pages.map((file) => ({ slug: slug(file) })),
    })),
  ];
}

/** The tag of the release the sources belong to: the links out of the guide go there. */
export function releaseRef(cargoToml) {
  const version = /^version\s*=\s*"([^"]+)"/m.exec(cargoToml)?.[1];
  if (version === undefined) throw new Error('no version in Cargo.toml');
  return `v${version}`;
}

/** Writes the pages, the sidebar and the icon of the site of the repository `root`. */
export function sync(root, site = join(root, 'site')) {
  const ref = releaseRef(readFileSync(join(root, 'Cargo.toml'), 'utf8'));
  const indexes = {};
  for (const lang of LANGS) {
    const source = join(root, 'docs', lang);
    const output = join(site, 'src/content/docs', lang === 'en' ? '' : lang, 'docs');
    rmSync(output, { recursive: true, force: true });
    mkdirSync(output, { recursive: true });
    const files = readdirSync(source).filter((file) => file.endsWith('.md'));
    indexes[lang] = readFileSync(join(source, INDEX), 'utf8');
    const listed = new Set(readIndex(indexes[lang]).flatMap((section) => section.pages));
    for (const file of files) {
      if (file !== INDEX && !listed.has(file)) {
        throw new Error(`docs/${lang}/${file} is not listed in the index`);
      }
      const page = convertPage(readFileSync(join(source, file), 'utf8'), lang, ref);
      writeFileSync(join(output, file === INDEX ? 'index.md' : file), page);
    }
  }
  mkdirSync(join(site, 'src/generated'), { recursive: true });
  const json = `${JSON.stringify(sidebar(indexes), null, 2)}\n`;
  writeFileSync(join(site, 'src/generated/sidebar.json'), json);
  mkdirSync(join(site, 'public'), { recursive: true });
  copyFileSync(join(root, 'packaging/graphene.svg'), join(site, 'public/favicon.svg'));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  sync(resolve(dirname(fileURLToPath(import.meta.url)), '../..'));
}
