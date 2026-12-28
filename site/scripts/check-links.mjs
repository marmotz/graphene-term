// Fails on a link of the built site which leads to a missing page or anchor.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

// Only serves to resolve relative links.
const BASE = 'http://site.invalid';
// A start tag with its attributes: a quoted value can hold a `>`.
const TAG = /<([a-zA-Z][\w:-]*)((?:\s+[^\s"'<>/=]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*)\s*\/?>/g;
const ATTRIBUTE = /([^\s"'<>/=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;

function decodeEntities(text) {
  return text
    .replace(/&#x([0-9a-f]+);/gi, (_, code) => String.fromCodePoint(Number.parseInt(code, 16)))
    .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)))
    .replace(/&quot;/g, '"')
    .replace(/&amp;/g, '&');
}

/** The anchors and the links of an HTML page. */
export function parsePage(html) {
  const ids = new Set();
  const links = [];
  const markup = html.replace(/<!--[\s\S]*?-->|<(script|style)\b[\s\S]*?<\/\1>/gi, '');
  for (const [, tag, attributes] of markup.matchAll(TAG)) {
    for (const [, name, double, single, bare] of attributes.matchAll(ATTRIBUTE)) {
      const value = decodeEntities(double ?? single ?? bare ?? '');
      if (name === 'id') ids.add(value);
      if (name === 'href' && tag.toLowerCase() === 'a') links.push(value);
    }
  }
  return { ids, links };
}

function decode(text) {
  try {
    return decodeURIComponent(text);
  } catch {
    return text;
  }
}

/** The broken links of the site built in `dist`, one message each. */
export function checkLinks(dist) {
  const pages = new Map();
  const page = (file) => {
    if (!pages.has(file)) pages.set(file, parsePage(readFileSync(file, 'utf8')));
    return pages.get(file);
  };
  const errors = [];
  const files = readdirSync(dist, { recursive: true }).filter((file) => file.endsWith('.html'));
  for (const file of files.sort()) {
    const path = `/${file.split(sep).join('/')}`.replace(/\/index\.html$/, '/');
    for (const link of page(join(dist, file)).links) {
      const url = new URL(link, `${BASE}${path}`);
      if (url.origin !== BASE) continue;
      let target = join(dist, decode(url.pathname));
      if (existsSync(target) && statSync(target).isDirectory()) {
        target = join(target, 'index.html');
      }
      const from = relative(dist, join(dist, file));
      if (!existsSync(target)) {
        errors.push(`${from}: missing page ${link}`);
        continue;
      }
      const anchor = decode(url.hash.slice(1));
      if (anchor !== '' && target.endsWith('.html') && !page(target).ids.has(anchor)) {
        errors.push(`${from}: missing anchor ${link}`);
      }
    }
  }
  return errors;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const dist = resolve(dirname(fileURLToPath(import.meta.url)), '../dist');
  if (!existsSync(dist)) {
    console.error(`${dist} does not exist: build the site first`);
    process.exit(1);
  }
  const errors = checkLinks(dist);
  if (errors.length > 0) {
    console.error(errors.join('\n'));
    console.error(`${errors.length} broken link(s)`);
    process.exit(1);
  }
  console.log('Every link leads to a page and an anchor of the site.');
}
