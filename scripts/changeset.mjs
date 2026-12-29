#!/usr/bin/env node
// Track user-visible changes as one file per change (see .changeset/README.md).
//
// Node.js 22 or later, standard library only. Works on the git repository of the current
// directory.

import { execFileSync } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline/promises";
import { parseArgs } from "node:util";

const USAGE = `usage: node scripts/changeset.mjs <command>

  add [--type <type>] [--message <en>] [--fr <text>] [--es <text>] [--de <text>] [--it <text>]
      [--guide <page.md#anchor>]           create a changeset, asking for what is missing
  check --base <ref>                       require a changeset added since <ref>
  release [--as <X.Y.Z>] [--dry-run]       turn the changesets into a version and its changelog
                                           (scripts/release.mjs also captures the screenshots)
  render                                   regenerate the Markdown changelogs from changelog.toml
  notes <X.Y.Z>                            print the changelog of a version, which needs its summary

types: breaking, removed, feature, deprecated, change, performance, security, fix, none`;

const DIRECTORY = ".changeset";
const README = "README.md";
const JOURNAL = "changelog.toml";
const MANIFEST = "Cargo.toml";
const LOCKFILE = "Cargo.lock";
const PACKAGE = "graphene";
const GUIDE_DIRECTORY = "docs/en";
/** The languages of the texts, English first. */
const LANGUAGES = ["en", "fr", "es", "de", "it"];
const LANGUAGE_NAMES = {
  en: "English",
  fr: "French",
  es: "Spanish",
  de: "German",
  it: "Italian",
};
/** The Markdown changelog of each language. */
const MARKDOWN = {
  en: "CHANGELOG.md",
  fr: "CHANGELOG.fr.md",
  es: "CHANGELOG.es.md",
  de: "CHANGELOG.de.md",
  it: "CHANGELOG.it.md",
};
const NOTICES = {
  en: "_This file is generated from `changelog.toml`: do not edit it by hand._",
  fr: "_Ce fichier est généré depuis `changelog.toml` : ne le modifiez pas à la main._",
  es: "_Este archivo se genera desde `changelog.toml`: no lo edite a mano._",
  de: "_Diese Datei wird aus `changelog.toml` erzeugt: bitte nicht von Hand bearbeiten._",
  it: "_Questo file è generato da `changelog.toml`: non modificarlo a mano._",
};
/** Sections of the Markdown changelogs, in order, with their title in each language. */
const SECTIONS = [
  [
    "breaking",
    {
      en: "Breaking changes",
      fr: "Changements incompatibles",
      es: "Cambios incompatibles",
      de: "Inkompatible Änderungen",
      it: "Modifiche incompatibili",
    },
  ],
  [
    "removed",
    { en: "Removed", fr: "Suppressions", es: "Eliminaciones", de: "Entfernt", it: "Rimosso" },
  ],
  [
    "feature",
    { en: "Features", fr: "Nouveautés", es: "Novedades", de: "Neuerungen", it: "Novità" },
  ],
  [
    "deprecated",
    {
      en: "Deprecated",
      fr: "Obsolescences",
      es: "Obsolescencias",
      de: "Veraltet",
      it: "Deprecato",
    },
  ],
  [
    "change",
    { en: "Changes", fr: "Changements", es: "Cambios", de: "Änderungen", it: "Modifiche" },
  ],
  [
    "performance",
    {
      en: "Performance",
      fr: "Performances",
      es: "Rendimiento",
      de: "Leistung",
      it: "Prestazioni",
    },
  ],
  [
    "security",
    { en: "Security", fr: "Sécurité", es: "Seguridad", de: "Sicherheit", it: "Sicurezza" },
  ],
  [
    "fix",
    {
      en: "Fixes",
      fr: "Correctifs",
      es: "Correcciones",
      de: "Fehlerbehebungen",
      it: "Correzioni",
    },
  ],
];
/** The title of the folded detail of a version that has a summary. */
const ALL_CHANGES = {
  en: "All changes",
  fr: "Tous les changements",
  es: "Todos los cambios",
  de: "Alle Änderungen",
  it: "Tutte le modifiche",
};
const CHANGE_TYPES = SECTIONS.map(([type]) => type);
/** The types whose changes a summary cannot leave out. */
const SUMMARY_REQUIRED_TYPES = ["breaking", "removed", "security"];
const TYPES = [...CHANGE_TYPES, "none"];
const SLUG_WORDS = 6;
const CHANGESET_KEYS = ["type", "guide", ...LANGUAGES];
const ENTRY_KEYS = ["type", "pr", "commit", "guide", ...LANGUAGES];
const SUMMARY_KEYS = ["type", "guide", ...LANGUAGES];

function git(root, ...args) {
  try {
    return execFileSync("git", args, {
      cwd: root,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (error) {
    const reason = error.stderr?.trim() || error.message;
    throw new Error(`git ${args[0]} failed: ${reason}`);
  }
}

function repositoryRoot() {
  return git(process.cwd(), "rev-parse", "--show-toplevel").replace(/\r?\n$/, "");
}

function checkType(type) {
  if (!TYPES.includes(type)) {
    throw new Error(`unknown type "${type}" (expected one of: ${TYPES.join(", ")})`);
  }
}

/** Splits a Markdown text into lines and tells which ones belong to a fenced code block. */
function markCode(text) {
  let fence = null;
  const lines = text.split("\n").map((line) => {
    const [, marker, info] = line.match(/^\s*(`{3,}|~{3,})(.*)$/) ?? [];
    if (fence) {
      if (marker?.[0] === fence[0] && marker.length >= fence.length && !info.trim()) {
        fence = null;
      }
      return { line, code: true };
    }
    // Backticks after the marker: inline code, not a block.
    if (marker && !(marker[0] === "`" && info.includes("`"))) {
      fence = marker;
      return { line, code: true };
    }
    return { line, code: false };
  });
  return { lines, closed: fence === null };
}

/** Rejects a text that is missing or that the changelog cannot show. */
function checkText(type, text) {
  if (text === "" && type !== "none") {
    throw new Error("the description is empty (only the type none allows it)");
  }
  if (/[\u0000-\u0008\u000b-\u001f\u007f]/.test(text)) {
    throw new Error("control characters are not allowed in the description");
  }
  const { lines } = markCode(text);
  if (lines.some(({ code }) => code)) {
    throw new Error("code blocks are not allowed in the description (inline `code` is)");
  }
  let previous = "";
  for (const { line } of lines) {
    const underlined = previous.trim() !== "" && /^ {0,3}(=+|-+)\s*$/.test(line);
    if (/^ {0,3}#{1,6}(\s|$)/.test(line) || underlined) {
      throw new Error(`headings are not allowed in the description: "${line.trim()}"`);
    }
    if (/^ {0,3}>/.test(line)) {
      throw new Error(`quotes are not allowed in the description: "${line.trim()}"`);
    }
    const inline = line.replace(/`[^`]*`/g, "");
    if (/!\[/.test(inline)) {
      throw new Error(`images are not allowed in the description: "${line.trim()}"`);
    }
    const html = inline
      .replace(/<[A-Za-z][A-Za-z0-9+.-]*:[^\s<>]*>/g, "")
      .match(/<\/?[A-Za-z][^>]*>|<!--/)?.[0];
    if (html) {
      throw new Error(`HTML is not allowed in the description: "${html}"`);
    }
    previous = line;
  }
}

/** The anchors GitHub gives to the headings of a Markdown page. */
function headingAnchors(markdown) {
  const seen = new Map();
  const anchors = new Set();
  for (const { line, code } of markCode(markdown).lines) {
    const heading = code ? undefined : line.match(/^ {0,3}#{1,6}\s+(.*?)(?:\s+#+)?\s*$/)?.[1];
    if (heading === undefined) {
      continue;
    }
    const slug = heading
      .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
      .replace(/[`*~]/g, "")
      .trim()
      .toLowerCase()
      .replace(/[^\p{L}\p{N}\p{M} _-]/gu, "")
      .replace(/ /g, "-");
    const count = seen.get(slug) ?? 0;
    seen.set(slug, count + 1);
    anchors.add(count === 0 ? slug : `${slug}-${count}`);
  }
  return anchors;
}

/** Rejects a guide page that does not exist in the English guide, or an unknown anchor. */
function checkGuide(root, guide) {
  const [page, anchor] = guide.split("#");
  if (!/^[A-Za-z0-9_-]+(\/[A-Za-z0-9_-]+)*\.md$/.test(page) || guide.split("#").length > 2) {
    throw new Error(`guide "${guide}" must be a page like page.md or page.md#anchor`);
  }
  const path = join(root, GUIDE_DIRECTORY, page);
  if (!existsSync(path)) {
    throw new Error(`guide "${guide}": ${GUIDE_DIRECTORY}/${page} does not exist`);
  }
  if (anchor !== undefined && !headingAnchors(readFileSync(path, "utf8")).has(anchor)) {
    throw new Error(`guide "${guide}": ${GUIDE_DIRECTORY}/${page} has no heading with that anchor`);
  }
}

/** Reads the escapes of a TOML basic string. */
function unescapeToml(text, multiline) {
  return text.replace(
    /\\(?:([btnfr"\\])|u([0-9A-Fa-f]{4})|U([0-9A-Fa-f]{8})|[ \t]*\n\s*)|\\(.)/gs,
    (match, simple, short, long, other) => {
      if (other !== undefined || (!simple && !short && !long && !multiline)) {
        throw new Error(`unsupported escape "${match}"`);
      }
      if (simple) {
        return { b: "\b", t: "\t", n: "\n", f: "\f", r: "\r", '"': '"', "\\": "\\" }[simple];
      }
      if (short || long) {
        return String.fromCodePoint(Number.parseInt(short ?? long, 16));
      }
      return "";
    },
  );
}

/**
 * Reads the value that starts after the `=` of a line: a string (basic or literal, on one
 * or several lines) or a non-negative integer. Returns it with the index of the last line
 * it covers.
 */
function readTomlValue(lines, first, rest) {
  const afterValue = (tail) => {
    if (!/^\s*(#.*)?$/.test(tail)) {
      throw new Error(`unexpected text after the value: ${tail.trim()}`);
    }
  };
  const integer = rest.match(/^(0|[1-9]\d*)\s*(#.*)?$/);
  if (integer) {
    return { value: Number(integer[1]), last: first };
  }
  const delimiter = ["\"\"\"", "'''", "\"", "'"].find((open) => rest.startsWith(open));
  if (!delimiter) {
    throw new Error(`unsupported value (expected a string or an integer): ${rest}`);
  }
  const basic = delimiter[0] === '"';
  const multiline = delimiter.length === 3;
  let buffer = rest.slice(delimiter.length);
  let last = first;
  for (;;) {
    let close = -1;
    for (let index = 0; index < buffer.length; index += 1) {
      if (basic && buffer[index] === "\\") {
        index += 1;
      } else if (buffer.startsWith(delimiter, index)) {
        close = index;
        break;
      }
    }
    if (close !== -1) {
      let body = buffer.slice(0, close);
      afterValue(buffer.slice(close + delimiter.length));
      if (multiline && body.startsWith("\n")) {
        body = body.slice(1);
      }
      return { value: basic ? unescapeToml(body, multiline) : body, last };
    }
    if (!multiline || last + 1 >= lines.length) {
      throw new Error("the string is not closed");
    }
    last += 1;
    buffer += `\n${lines[last]}`;
  }
}

/**
 * Reads the subset of TOML used by the changesets and the journal: `key = value` lines
 * (strings, non-negative integers), comments, and the `[[versions]]`,
 * `[[versions.summary]]` and `[[versions.entries]]` tables. Anything else is refused with
 * its line.
 */
function parseToml(source) {
  const lines = source.replace(/\r\n/g, "\n").split("\n");
  const root = {};
  let table = root;
  for (let number = 0; number < lines.length; number += 1) {
    const fail = (message) => new Error(`line ${number + 1}: ${message}`);
    const line = lines[number].trim();
    if (line === "" || line.startsWith("#")) {
      continue;
    }
    const header = line.match(/^\[\[\s*([^\]\s]+)\s*\]\]\s*(#.*)?$/)?.[1];
    if (header === "versions") {
      table = {};
      (root.versions ??= []).push(table);
      continue;
    }
    const list = header?.match(/^versions\.(entries|summary)$/)?.[1];
    if (list !== undefined) {
      const version = root.versions?.at(-1);
      if (!version) {
        throw fail(`[[${header}]] comes before any [[versions]]`);
      }
      table = {};
      (version[list] ??= []).push(table);
      continue;
    }
    if (line.startsWith("[")) {
      throw fail(
        `unsupported table ${line} (only [[versions]], [[versions.summary]] and [[versions.entries]])`,
      );
    }
    const [, key, rest] = lines[number].match(/^\s*([A-Za-z0-9_-]+)\s*=\s*(.*)$/) ?? [];
    if (key === undefined) {
      throw fail(`expected key = value: ${line}`);
    }
    if (Object.hasOwn(table, key)) {
      throw fail(`duplicate key "${key}"`);
    }
    try {
      const { value, last } = readTomlValue(lines, number, rest.trimEnd());
      table[key] = value;
      number = last;
    } catch (error) {
      throw fail(error.message);
    }
  }
  return root;
}

/** A TOML string on one line, or a multi-line string when the text has several lines. */
function tomlString(text) {
  if (!text.includes("\n")) {
    return `"${text.replace(/\\/g, "\\\\").replace(/"/g, '\\"')}"`;
  }
  return tomlBlock(text);
}

/** A TOML multi-line string, the text on its own lines. */
function tomlBlock(text) {
  const escaped = text.replace(/\\/g, "\\\\").replace(/"{3,}/g, (run) => run.replace(/"/g, '\\"'));
  return `"""\n${escaped}\n"""`;
}

/** Whether a text of a changeset or of the journal is a non-empty string. */
function isText(value) {
  return typeof value === "string" && value.trim() !== "";
}

/** The keys of a table that are not in the list. */
function unknownKey(table, allowed) {
  return Object.keys(table).find((key) => !allowed.includes(key));
}

function parseChangeset(root, content) {
  const data = parseToml(content);
  const unknown = unknownKey(data, CHANGESET_KEYS);
  if (unknown !== undefined) {
    throw new Error(`unknown key "${unknown}" (expected: ${CHANGESET_KEYS.join(", ")})`);
  }
  if (data.type === undefined) {
    throw new Error("the file has no type");
  }
  if (typeof data.type !== "string") {
    throw new Error("type must be a string");
  }
  checkType(data.type);
  const texts = {};
  for (const language of LANGUAGES) {
    const value = data[language];
    if (value !== undefined && typeof value !== "string") {
      throw new Error(`${language}: the description must be a string`);
    }
    const text = (value ?? "").trim();
    try {
      // The text of the type none is optional, whatever the language.
      if (text !== "" || data.type !== "none") {
        checkText(data.type, text);
      }
    } catch (error) {
      throw new Error(`${language}: ${error.message}`);
    }
    if (text !== "") {
      texts[language] = text;
    }
  }
  if (data.guide !== undefined) {
    if (typeof data.guide !== "string") {
      throw new Error("guide must be a string");
    }
    checkGuide(root, data.guide);
  }
  return { type: data.type, guide: data.guide, texts };
}

/** Reads every changeset; one error lists all the invalid files. */
function readChangesets(root) {
  const directory = join(root, DIRECTORY);
  const names = existsSync(directory) ? readdirSync(directory).sort() : [];
  const changesets = [];
  const errors = [];
  for (const name of names.filter((name) => name !== README)) {
    const path = `${DIRECTORY}/${name}`;
    try {
      if (name.endsWith(".md")) {
        throw new Error(
          "changesets are TOML files now: create one with `node scripts/changeset.mjs add`" +
            ` (format in ${DIRECTORY}/${README})`,
        );
      }
      if (name.endsWith(".toml")) {
        changesets.push({ path, ...parseChangeset(root, readFileSync(join(root, path), "utf8")) });
      }
    } catch (error) {
      errors.push(`${path}: ${error.message}`);
    }
  }
  if (errors.length > 0) {
    throw new Error(errors.join("\n"));
  }
  return changesets;
}

const PACKAGE_TABLE = /^\[package\][^\n]*\n(?:(?!\[)[^\n]*\n?)*/m;

/** A string of the [package] table of a Cargo.toml. */
function packageField(manifest, field) {
  const table = manifest.match(PACKAGE_TABLE)?.[0] ?? "";
  const value = table.match(new RegExp(`^${field}\\s*=\\s*"([^"]+)"`, "m"))?.[1];
  if (!value) {
    throw new Error(`${MANIFEST}: no ${field} in [package]`);
  }
  return value;
}

/** Replaces the only match of the pattern, whose groups surround the version. */
function replaceVersion(path, content, pattern, current, next) {
  const matches = [...content.matchAll(pattern)];
  if (matches.length !== 1 || matches[0][2] !== current) {
    throw new Error(`${path}: expected the version ${current} of ${PACKAGE} exactly once`);
  }
  return content.replace(pattern, (_, before, _version, after) => before + next + after);
}

function parseVersion(version) {
  const match = version.match(/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/);
  if (!match) {
    throw new Error(`invalid version "${version}" (expected X.Y.Z)`);
  }
  return match.slice(1).map(Number);
}

/** The version that follows `current` for the given types of changes. */
function nextVersion(current, types) {
  const [major, minor, patch] = parseVersion(current);
  const breaking = types.has("breaking") || types.has("removed");
  if (major > 0 && breaking) {
    return `${major + 1}.0.0`;
  }
  if (breaking || types.has("feature")) {
    return `${major}.${minor + 1}.0`;
  }
  return `${major}.${minor}.${patch + 1}`;
}

function checkGreater(version, current) {
  const next = parseVersion(version);
  const previous = parseVersion(current);
  const index = next.findIndex((part, index) => part !== previous[index]);
  if (index === -1 || next[index] < previous[index]) {
    throw new Error(`the version ${version} must be greater than ${current}`);
  }
}

/** When a changeset was added, and the pull request or commit that added it. */
function origin(root, path) {
  // A file that is not committed may reuse the name of an older one.
  if (!git(root, "ls-tree", "--name-only", "HEAD", "--", path)) {
    return { date: Infinity };
  }
  const [commit, date, subject] = git(
    root,
    "log",
    "-1",
    "--no-show-signature",
    "--no-renames",
    "--diff-filter=A",
    "--format=%H%x09%ct%x09%s",
    "--",
    path,
  )
    .trim()
    .split("\t");
  const pullRequest = subject?.match(/\(#(\d+)\)$/)?.[1];
  return pullRequest ? { date: Number(date), pr: Number(pullRequest) } : { date: Number(date), commit };
}

/** The entries of the journal for the changesets, in the order they were added. */
function journalEntries(root, changes) {
  return changes
    .map((change) => ({ change, ...origin(root, change.path) }))
    .sort(
      (a, b) =>
        (a.date === b.date ? 0 : a.date - b.date) || (a.change.path < b.change.path ? -1 : 1),
    )
    .map(({ change, pr, commit }) => ({
      type: change.type,
      ...(pr === undefined ? {} : { pr }),
      ...(commit === undefined ? {} : { commit }),
      ...(change.guide === undefined ? {} : { guide: change.guide }),
      ...Object.fromEntries(LANGUAGES.map((language) => [language, change.texts[language]])),
    }));
}

/** The link of an entry to its pull request or commit, as written after its text. */
function entryLink(repository, entry) {
  if (entry.pr !== undefined) {
    return `([#${entry.pr}](${repository}/pull/${entry.pr}))`;
  }
  if (entry.commit !== undefined) {
    return `([${entry.commit.slice(0, 7)}](${repository}/commit/${entry.commit}))`;
  }
  return "";
}

/** Writes a description as a list item, with the link after its first paragraph. */
function listItem(text, link) {
  const { lines } = markCode(text);
  if (link) {
    const end = lines.findIndex(
      ({ line, code }) => code || !line.trim() || /^\s*(?:[-*+>]|\d+[.)])(?:\s|$)/.test(line),
    );
    if (end === 0) {
      // No paragraph to complete: the text starts with a list, a quote or code.
      lines.push({ line: "" }, { line: link });
    } else {
      const last = lines.at(end === -1 ? -1 : end - 1);
      last.line = `${last.line.trimEnd()} ${link}`;
    }
  }
  const [first, ...rest] = lines.map(({ line }) => line);
  return [`- ${first}`, ...rest.map((line) => (line.trim() ? `  ${line}` : ""))].join("\n");
}

/**
 * The sections of the entries or summary points of a version in a language, the title of
 * each at the given Markdown level.
 */
function renderSections(version, changes, language, repository, level) {
  return SECTIONS.flatMap(([type, titles]) => {
    const items = changes
      .filter((entry) => entry.type === type)
      .map((entry) => {
        if (!isText(entry[language])) {
          const start = entry.en.slice(0, 40).replace(/\s+/g, " ");
          throw new Error(
            `${JOURNAL}: version ${version.version}: the ${language} text of "${start}" is missing`,
          );
        }
        return listItem(entry[language], entryLink(repository, entry));
      });
    return items.length > 0 ? [`${level} ${titles[language]}\n\n${items.join("\n")}\n`] : [];
  }).join("\n");
}

/**
 * The text of a version: its summary, then its detail folded away. A version without a
 * summary only shows its detail.
 */
function renderBody(version, language, repository, level) {
  const sections = (changes) => renderSections(version, changes, language, repository, level);
  const summary = sections(version.summary);
  const detail = sections(version.entries);
  if (!summary || !detail) {
    return summary || detail;
  }
  // The blank lines make GitHub read the Markdown inside the HTML block.
  const title = `<summary>${ALL_CHANGES[language]}</summary>`;
  return `${summary}\n<details>\n${title}\n\n${detail}\n</details>\n`;
}

/** A version of the Markdown changelog: its title and its text. */
function renderVersion(version, language, repository) {
  const body = renderBody(version, language, repository, "###");
  return `## ${version.version} - ${version.date}\n${body && `\n${body}`}`;
}

/** The Markdown changelog of a language. */
function renderMarkdown(journal, language, repository) {
  const versions = journal.versions.map((version) => renderVersion(version, language, repository));
  return [`# Changelog\n\n${NOTICES[language]}\n`, ...versions].join("\n");
}

/** Every Markdown changelog, by path. */
function renderAllMarkdown(journal, repository) {
  return Object.fromEntries(
    LANGUAGES.map((language) => [MARKDOWN[language], renderMarkdown(journal, language, repository)]),
  );
}

/** Checks the summary of a version, which may be absent, and returns it with trimmed texts. */
function readSummary(table, entries, fail) {
  const summary = (table.summary ?? []).map((point, index) => {
    const where = `version ${table.version}: summary ${index + 1}`;
    const unknown = unknownKey(point, SUMMARY_KEYS);
    if (unknown !== undefined) {
      throw fail(`${where}: unknown key "${unknown}"`);
    }
    if (!CHANGE_TYPES.includes(point.type)) {
      throw fail(`${where}: type must be one of ${CHANGE_TYPES.join(", ")}`);
    }
    if (point.guide !== undefined && typeof point.guide !== "string") {
      throw fail(`${where}: guide must be a string`);
    }
    const texts = LANGUAGES.map((language) => {
      if (point[language] !== undefined && typeof point[language] !== "string") {
        throw fail(`${where}: ${language} must be a string`);
      }
      const text = (point[language] ?? "").trim();
      try {
        checkText(point.type, text);
      } catch (error) {
        throw fail(`${where}: ${language}: ${error.message}`);
      }
      return [language, text];
    });
    return { ...point, ...Object.fromEntries(texts) };
  });
  if (summary.length > 0) {
    const missing = SUMMARY_REQUIRED_TYPES.find(
      (type) =>
        entries.some((entry) => entry.type === type) && !summary.some((point) => point.type === type),
    );
    if (missing !== undefined) {
      throw fail(
        `version ${table.version}: the summary has no "${missing}" point, ` +
          "although the version has entries of that type",
      );
    }
  }
  return summary;
}

/** Reads and checks `changelog.toml`; an absent file is an empty journal. */
function readJournal(root) {
  const path = join(root, JOURNAL);
  if (!existsSync(path)) {
    return { versions: [] };
  }
  let data;
  try {
    data = parseToml(readFileSync(path, "utf8"));
  } catch (error) {
    throw new Error(`${JOURNAL}: ${error.message}`);
  }
  const fail = (message) => new Error(`${JOURNAL}: ${message}`);
  if (unknownKey(data, ["versions"]) !== undefined) {
    throw fail(`unknown key "${unknownKey(data, ["versions"])}" outside the versions`);
  }
  const versions = (data.versions ?? []).map((table) => {
    const unknown = unknownKey(table, ["version", "date", "summary", "entries"]);
    if (unknown !== undefined) {
      throw fail(`unknown version key "${unknown}"`);
    }
    try {
      parseVersion(String(table.version));
    } catch (error) {
      throw fail(error.message);
    }
    if (!/^\d{4}-\d{2}-\d{2}$/.test(table.date ?? "")) {
      throw fail(`version ${table.version}: the date must be YYYY-MM-DD`);
    }
    const entries = (table.entries ?? []).map((entry, index) => {
      const where = `version ${table.version}: entry ${index + 1}`;
      const unknown = unknownKey(entry, ENTRY_KEYS);
      if (unknown !== undefined) {
        throw fail(`${where}: unknown key "${unknown}"`);
      }
      if (!CHANGE_TYPES.includes(entry.type)) {
        throw fail(`${where}: type must be one of ${CHANGE_TYPES.join(", ")}`);
      }
      if (!isText(entry.en)) {
        throw fail(`${where}: the English text is missing`);
      }
      for (const language of LANGUAGES) {
        if (entry[language] !== undefined && typeof entry[language] !== "string") {
          throw fail(`${where}: ${language} must be a string`);
        }
      }
      if (entry.pr !== undefined && (typeof entry.pr !== "number" || entry.commit !== undefined)) {
        throw fail(`${where}: give pr as an integer, and not together with commit`);
      }
      if (entry.commit !== undefined && !/^[0-9a-f]{7,40}$/.test(entry.commit)) {
        throw fail(`${where}: commit must be a hexadecimal hash`);
      }
      // The texts are written on their own lines, whose last end of line is not theirs.
      const texts = LANGUAGES.filter((language) => entry[language] !== undefined);
      return {
        ...entry,
        ...Object.fromEntries(texts.map((language) => [language, entry[language].trim()])),
      };
    });
    const summary = readSummary(table, entries, fail);
    return { version: table.version, date: table.date, summary, entries };
  });
  return { versions };
}

/** A summary point or an entry of `changelog.toml`, as a table of the given list. */
function changeTable(list, change) {
  const fields = [`type = "${change.type}"`];
  if (change.pr !== undefined) {
    fields.push(`pr = ${change.pr}`);
  }
  if (change.commit !== undefined) {
    fields.push(`commit = "${change.commit}"`);
  }
  if (change.guide !== undefined) {
    fields.push(`guide = ${tomlString(change.guide)}`);
  }
  for (const language of LANGUAGES.filter((language) => change[language] !== undefined)) {
    fields.push(`${language} = ${tomlString(change[language])}`);
  }
  return `[[versions.${list}]]\n${fields.join("\n")}\n`;
}

/** The text of `changelog.toml`. */
function serializeJournal(journal) {
  const tables = journal.versions.flatMap(({ version, date, summary, entries }) => [
    `[[versions]]\nversion = "${version}"\ndate = "${date}"\n`,
    ...summary.map((point) => changeTable("summary", point)),
    ...entries.map((entry) => changeTable("entries", entry)),
  ]);
  return tables.join("\n");
}

/** The repository URL of Cargo.toml, without a trailing `.git` or slash. */
function repositoryUrl(manifest) {
  return packageField(manifest, "repository").replace(/(\.git)?\/*$/, "");
}

/** A free file name made of the first words of the text. */
function fileName(root, type, text) {
  const words = text
    .normalize("NFKD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .match(/[a-z0-9]+/g);
  const slug = (words ?? [type]).slice(0, SLUG_WORDS).join("-").slice(0, 60);
  // Compared in lower case: some file systems ignore the case.
  const taken = new Set(
    [README, ...readdirSync(join(root, DIRECTORY))].map((name) => name.toLowerCase()),
  );
  let name = `${slug}.toml`;
  for (let index = 2; taken.has(name); index += 1) {
    name = `${slug}-${index}.toml`;
  }
  return name;
}

/** The options of `add` that hold the texts, by language. */
const TEXT_OPTIONS = { en: "message", fr: "fr", es: "es", de: "de", it: "it" };

/** Asks for the values that are not given on the command line. */
async function askMissing(values) {
  const answers = { ...values };
  const missing = [];
  if (answers.type === undefined) {
    missing.push("type");
  }
  if (answers.type !== "none") {
    missing.push(...Object.values(TEXT_OPTIONS).filter((option) => answers[option] === undefined));
  }
  if (missing.length === 0) {
    return answers;
  }
  if (!process.stdin.isTTY || !process.stdout.isTTY) {
    const flags = missing.map((option) => `--${option}`);
    throw new Error(`missing ${flags.join(", ")} (no terminal to ask for it)`);
  }

  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  const closed = once(terminal, "close").then(() => {
    throw new Error("cancelled");
  });
  // Closing the interface at the end also settles it, after the race.
  closed.catch(() => {});
  const ask = (question) => Promise.race([terminal.question(question), closed]);
  try {
    while (answers.type === undefined) {
      const answer = (await ask(`Type (${TYPES.join(", ")}): `)).trim();
      if (TYPES.includes(answer)) {
        answers.type = answer;
      }
    }
    for (const [language, option] of Object.entries(TEXT_OPTIONS)) {
      const optional = answers.type === "none";
      while (answers[option] === undefined && !optional) {
        const answer = await ask(`Description, in ${LANGUAGE_NAMES[language]}, for the users: `);
        if (answer.trim()) {
          answers[option] = answer;
        }
      }
    }
  } finally {
    terminal.close();
  }
  return answers;
}

async function add(args) {
  const { values } = parseArgs({
    args,
    options: {
      type: { type: "string" },
      guide: { type: "string" },
      ...Object.fromEntries(Object.values(TEXT_OPTIONS).map((option) => [option, { type: "string" }])),
    },
  });
  if (values.type !== undefined) {
    checkType(values.type);
  }
  const root = repositoryRoot();
  const answers = await askMissing(values);
  const texts = Object.fromEntries(
    Object.entries(TEXT_OPTIONS)
      .filter(([, option]) => answers[option] !== undefined)
      .map(([language, option]) => [language, answers[option].replace(/\r\n/g, "\n").trim()]),
  );
  const fields = [`type = "${answers.type}"`];
  if (answers.guide !== undefined) {
    fields.push(`guide = ${tomlString(answers.guide)}`);
  }
  const body = Object.entries(texts)
    .filter(([, text]) => text !== "" || answers.type !== "none")
    .map(([language, text]) => `${language} = ${tomlBlock(text)}`);
  const content = `${[fields.join("\n"), ...body].join("\n\n")}\n`;
  parseChangeset(root, content);

  mkdirSync(join(root, DIRECTORY), { recursive: true });
  const path = `${DIRECTORY}/${fileName(root, answers.type, texts.en ?? "")}`;
  writeFileSync(join(root, path), content, { flag: "wx" });
  console.log(`Created ${path}`);
}

function check(args) {
  const { values } = parseArgs({ args, options: { base: { type: "string" } } });
  if (!values.base) {
    throw new Error("check needs --base <ref>");
  }
  const root = repositoryRoot();
  const present = new Set(readChangesets(root).map((changeset) => changeset.path));

  const base = git(root, "merge-base", values.base, "HEAD").trim();
  const paths = (output) => output.split("\0").filter(Boolean);
  // Against the working tree, so that the command also works before committing.
  const added = [
    ...paths(
      git(root, "diff", "--name-only", "--no-renames", "--diff-filter=A", "-z", base, "--", DIRECTORY),
    ),
    ...paths(git(root, "ls-files", "--others", "--exclude-standard", "-z", "--", DIRECTORY)),
  ].filter((path) => present.has(path));
  if (added.length > 0) {
    console.log(`Changesets added: ${added.join(", ")}`);
    return;
  }

  const version = packageField(readFileSync(join(root, MANIFEST), "utf8"), "version");
  if (version !== packageField(git(root, "show", `${base}:${MANIFEST}`), "version")) {
    console.log(`Release of version ${version}: no changeset needed`);
    return;
  }
  throw new Error(`no changeset added since ${values.base}. Describe the change for the users:

  node scripts/changeset.mjs add

or, when it has no effect for them (internal documentation, CI, refactoring):

  node scripts/changeset.mjs add --type none`);
}

function release(args) {
  const { values } = parseArgs({
    args,
    options: {
      as: { type: "string" },
      "dry-run": { type: "boolean" },
    },
  });
  const root = repositoryRoot();
  const read = (path) => readFileSync(join(root, path), "utf8");
  const changesets = readChangesets(root);
  const changes = changesets.filter((changeset) => changeset.type !== "none");
  if (changes.length === 0) {
    throw new Error("nothing to release: no changeset describes a change for the users");
  }

  const manifest = read(MANIFEST);
  const current = packageField(manifest, "version");
  const version = values.as ?? nextVersion(current, new Set(changes.map(({ type }) => type)));
  checkGreater(version, current);
  const repository = repositoryUrl(manifest);
  const date = new Date().toISOString().slice(0, 10);

  // Everything is computed before the first write: an error changes no file.
  const previous = readJournal(root);
  if (previous.versions.some((entry) => entry.version === version)) {
    throw new Error(`${JOURNAL}: the version ${version} already exists`);
  }
  // The summary is written afterwards: `notes` requires it.
  const added = { version, date, summary: [], entries: journalEntries(root, changes) };
  const journal = { versions: [added, ...previous.versions] };
  const table = manifest.match(PACKAGE_TABLE)[0];
  const files = {
    [JOURNAL]: serializeJournal(journal),
    ...renderAllMarkdown(journal, repository),
    [MANIFEST]: manifest.replace(table, () =>
      replaceVersion(MANIFEST, table, /^(version\s*=\s*")([^"]+)(")/gm, current, version),
    ),
    [LOCKFILE]: replaceVersion(
      LOCKFILE,
      read(LOCKFILE),
      new RegExp(`^(name = "${PACKAGE}"\\r?\\nversion = ")([^"]+)(")`, "gm"),
      current,
      version,
    ),
  };
  if (values["dry-run"]) {
    const section = renderVersion(added, "en", repository);
    console.log(`${current} -> ${version} (dry run, nothing is written)\n\n${section.trimEnd()}`);
    return;
  }
  for (const [path, content] of Object.entries(files)) {
    writeFileSync(join(root, path), content);
  }
  for (const { path } of changesets) {
    rmSync(join(root, path));
  }
  console.log(`${current} -> ${version}: review the changes, then commit them`);
}

/** Regenerates the Markdown changelogs, for instance after a change of `changelog.toml`. */
function render(args) {
  parseArgs({ args });
  const root = repositoryRoot();
  const files = renderAllMarkdown(
    readJournal(root),
    repositoryUrl(readFileSync(join(root, MANIFEST), "utf8")),
  );
  for (const [path, content] of Object.entries(files)) {
    writeFileSync(join(root, path), content);
  }
  console.log(`Wrote ${Object.keys(files).join(", ")}`);
}

function notes(args) {
  const { positionals } = parseArgs({ args, allowPositionals: true });
  if (positionals.length !== 1) {
    throw new Error("notes needs one version: notes <X.Y.Z>");
  }
  const [version] = positionals;
  parseVersion(version);
  const root = repositoryRoot();
  const found = readJournal(root).versions.find((entry) => entry.version === version);
  if (!found) {
    throw new Error(`${JOURNAL}: no version ${version}`);
  }
  if (found.summary.length === 0) {
    const reason = found.entries.length === 0 ? "is empty" : "has no summary";
    throw new Error(`${JOURNAL}: the version ${version} ${reason}`);
  }
  // Only for the version being published: a page renamed later must not block a release
  // because of an older summary.
  for (const { guide } of found.summary.filter((point) => point.guide !== undefined)) {
    try {
      checkGuide(root, guide);
    } catch (error) {
      throw new Error(`${JOURNAL}: version ${version}: ${error.message}`);
    }
  }
  // The version is the title of the release: its sections are at the level of a title.
  const repository = repositoryUrl(readFileSync(join(root, MANIFEST), "utf8"));
  console.log(renderBody(found, "en", repository, "##").trim());
}

const COMMANDS = { add, check, release, render, notes };

async function main([command, ...args]) {
  if (command === "--help" || command === "help") {
    console.log(USAGE);
    return;
  }
  if (!Object.hasOwn(COMMANDS, command ?? "")) {
    throw new Error(command ? `unknown command "${command}"\n\n${USAGE}` : USAGE);
  }
  await COMMANDS[command](args);
}

try {
  await main(process.argv.slice(2));
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
