#!/usr/bin/env node
// List the English texts changed by a branch, and check that their translations followed
// (see "Ticket workflow" in AGENTS.md). Nothing is translated here, and nothing is
// written.
//
// The texts are compared between `git merge-base <base> HEAD` and the working tree, by
// unit: a section of a page of docs/en/ or of README.md (from a heading to the next one),
// or a message of i18n/en-US.ftl. The sections of a page are paired across languages by
// their rank. A translated unit is up to date when its text is no longer the one of the
// base.
//
// Node.js 22 or later, standard library only. Works on the git repository of the current
// directory.

import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";

const USAGE = `usage: node scripts/translations.mjs <command>

  list  [--base <ref>]                     show the English units changed since <ref>, with
                                           their diff and the places to translate
  check [--base <ref>] [--skip <unit>]...  fail when a translation did not follow

--base is develop by default. --skip takes a unit as check names it
(docs/en/themes.md#choose-a-theme, en-US.ftl:copy), for an English fix without effect on
the other languages.`;

const DEFAULT_BASE = "develop";
const LANGUAGES = ["fr", "es", "de", "it"];
/** Languages which only hold the messages where they differ: checked for those alone. */
const VARIANTS = ["en-GB", "fr-CA"];
const GUIDE_DIRECTORY = "docs/en";
const README = "README.md";
const README_TARGETS = [{ language: "fr", path: "README.fr.md" }];
const MESSAGES = "i18n/en-US.ftl";

class UsageError extends Error {}

function git(root, ...args) {
  return execFileSync("git", args, {
    cwd: root,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "pipe"],
    maxBuffer: 64 * 1024 * 1024,
  });
}

/** The files of the base commit and of the working tree. */
function repository(base) {
  const root = git(process.cwd(), "rev-parse", "--show-toplevel").trim();
  let commit;
  try {
    commit = git(root, "merge-base", base, "HEAD").trim();
  } catch {
    throw new Error(`no common commit between HEAD and the base: ${base}`);
  }
  const atBase = new Set(
    git(root, "ls-tree", "-r", "-z", "--name-only", commit).split("\0").filter(Boolean),
  );
  const text = (content) => content.replaceAll("\r\n", "\n");
  return {
    /** The text of `path` at the base, `null` when it did not exist. */
    before: (path) => (atBase.has(path) ? text(git(root, "show", `${commit}:${path}`)) : null),
    /** The text of `path` in the working tree, `null` when it does not exist. */
    now: (path) =>
      existsSync(join(root, path)) ? text(readFileSync(join(root, path), "utf8")) : null,
    /** The Markdown files of `directory`, at the base or in the working tree. */
    pages(directory) {
      const present = existsSync(join(root, directory))
        ? readdirSync(join(root, directory)).map((name) => `${directory}/${name}`)
        : [];
      const former = [...atBase].filter(
        (path) => path.startsWith(`${directory}/`) && !path.slice(directory.length + 1).includes("/"),
      );
      return [...new Set([...present, ...former])].filter((path) => path.endsWith(".md")).sort();
    },
  };
}

/** The pairs of indices of the longest common subsequence of two lists of strings. */
function commonSubsequence(a, b) {
  const lengths = Array.from({ length: a.length + 1 }, () => new Array(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      lengths[i][j] =
        a[i] === b[j] ? lengths[i + 1][j + 1] + 1 : Math.max(lengths[i + 1][j], lengths[i][j + 1]);
    }
  }
  const pairs = [];
  for (let i = 0, j = 0; i < a.length && j < b.length; ) {
    if (a[i] === b[j]) {
      pairs.push([i++, j++]);
    } else if (lengths[i + 1][j] >= lengths[i][j + 1]) {
      i++;
    } else {
      j++;
    }
  }
  return pairs;
}

/** The anchor GitHub gives a heading (same rule as `slug` in src/help/guide.rs). */
function slug(heading) {
  return heading
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
    .toLowerCase()
    .replace(/[^\p{Alphabetic}\p{Number} _-]/gu, "")
    .replaceAll(" ", "-");
}

/**
 * The sections of a Markdown file: each heading with the text up to the next one. What
 * precedes the first heading belongs to it. A `#` line of a code block is not a heading.
 */
function sections(markdown) {
  if (markdown === null) {
    return [];
  }
  const lines = markdown.split("\n");
  const headings = [];
  let fence = null;
  lines.forEach((line, index) => {
    const marker = /^\s*(`{3,}|~{3,})(.*)$/.exec(line);
    if (fence !== null) {
      if (marker && marker[1].startsWith(fence) && marker[2].trim() === "") {
        fence = null;
      }
    } else if (marker) {
      fence = marker[1];
    } else {
      const heading = /^ {0,3}(#{1,6})(?:\s+(.*?))?(?:\s+#+)?\s*$/.exec(line);
      if (heading) {
        headings.push({ index, level: heading[1].length, title: heading[2] ?? "" });
      }
    }
  });
  const seen = new Map();
  return headings.map((heading, rank) => {
    const base = slug(heading.title);
    const count = seen.get(base) ?? 0;
    seen.set(base, count + 1);
    const start = rank === 0 ? 0 : heading.index;
    const end = headings[rank + 1]?.index ?? lines.length;
    return {
      level: heading.level,
      title: heading.title,
      anchor: count === 0 ? base : `${base}-${count}`,
      line: heading.index + 1,
      text: lines.slice(start, end).join("\n").trimEnd(),
    };
  });
}

/**
 * The sections changed between two versions of a page, as `{ before, now }` ranks: an
 * added section has no `before`, a removed one no `now`.
 */
function changedSections(before, now) {
  const same = commonSubsequence(
    before.map((section) => section.text),
    now.map((section) => section.text),
  );
  const oldLeft = new Set(before.keys());
  const newLeft = new Set(now.keys());
  for (const [i, j] of same) {
    oldLeft.delete(i);
    newLeft.delete(j);
  }
  const changes = [];
  const pair = (matches) => {
    for (const j of [...newLeft]) {
      const i = [...oldLeft].find((candidate) => matches(candidate, j));
      if (i !== undefined) {
        changes.push({ before: i, now: j });
        oldLeft.delete(i);
        newLeft.delete(j);
      }
    }
  };
  pair((i, j) => before[i].level === now[j].level && before[i].title === now[j].title);
  // A renamed heading: same level, between the same two unchanged sections.
  const gap = (rank, side) => same.filter((match) => match[side] < rank).length;
  pair((i, j) => before[i].level === now[j].level && gap(i, 0) === gap(j, 1));
  changes.push(...[...newLeft].map((j) => ({ before: null, now: j })));
  changes.push(...[...oldLeft].map((i) => ({ before: i, now: null })));
  const rank = (change) => change.now ?? change.before;
  return changes.sort((a, b) => rank(a) - rank(b));
}

/** The units of one Markdown page, in its English and translated files. */
function pageUnits(files, path, targets) {
  const before = sections(files.before(path));
  const now = sections(files.now(path));
  const changes = changedSections(before, now);
  if (changes.length === 0) {
    return [];
  }
  const translations = targets.map((target) => {
    const old = sections(files.before(target.path));
    const content = files.now(target.path);
    const current = sections(content);
    const same = commonSubsequence(
      old.map((section) => section.text),
      current.map((section) => section.text),
    );
    const kept = new Set(same.map(([i]) => i));
    const keptNow = new Set(same.map(([, j]) => j));
    const aligned =
      current.length === now.length &&
      current.every((section, rank) => section.level === now[rank].level);
    return { ...target, content, old, current, kept, keptNow, aligned };
  });
  return changes.map((change) => {
    const english = change.now === null ? before[change.before] : now[change.now];
    const status = change.before === null ? "added" : change.now === null ? "removed" : "changed";
    return {
      id: `${path}#${english.anchor}`,
      status,
      before: change.before === null ? "" : before[change.before].text,
      now: change.now === null ? "" : now[change.now].text,
      targets: translations.map((translation) => {
        const { aligned, current, old, kept, keptNow } = translation;
        let done;
        if (status === "added") {
          done = aligned && !keptNow.has(change.now);
        } else if (status === "removed") {
          done = aligned && !kept.has(change.before);
        } else {
          done = current.length > 0 && !kept.has(change.before);
        }
        // Where to translate: the section at the same rank once the structures match,
        // else the one of the base, found again in the working tree.
        let line;
        if (aligned && change.now !== null) {
          line = current[change.now].line;
        } else {
          const rank = change.before ?? change.now;
          const former = old[rank];
          line = former
            ? (current.find((section) => section.text === former.text) ?? current[rank])?.line
            : undefined;
        }
        return {
          language: translation.language,
          path: translation.path,
          done,
          place:
            translation.content === null
              ? `${translation.path} (${status === "removed" ? "removed" : "new file"})`
              : `${translation.path}:${line ?? lastLine(translation.content)}`,
        };
      }),
    };
  });
}

function lastLine(content) {
  return content.trimEnd().split("\n").length;
}

/** The messages of a Fluent file by identifier, comments left out. */
function messages(content) {
  const found = new Map();
  if (content === null) {
    return found;
  }
  let message = null;
  content.split("\n").forEach((line, index) => {
    const start = /^(-?[A-Za-z][A-Za-z0-9_-]*)[ \t]*=/.exec(line);
    if (start) {
      message = { line: index + 1, lines: [line.trimEnd()] };
      found.set(start[1], message);
    } else if (line.startsWith("#")) {
      message = null;
    } else {
      // Indented lines, and the closing brace of a selector, which may not be.
      message?.lines.push(line.trimEnd());
    }
  });
  for (const entry of found.values()) {
    entry.text = entry.lines.join("\n").trimEnd();
  }
  return found;
}

/** The units of the interface messages. */
function messageUnits(files) {
  const before = messages(files.before(MESSAGES));
  const now = messages(files.now(MESSAGES));
  const changed = [...new Set([...now.keys(), ...before.keys()])].filter(
    (id) => before.get(id)?.text !== now.get(id)?.text,
  );
  if (changed.length === 0) {
    return [];
  }
  const translations = [...LANGUAGES, ...VARIANTS].map((language) => {
    const path = `i18n/${language}.ftl`;
    const content = files.now(path);
    return {
      language,
      path,
      content: content ?? "",
      old: messages(files.before(path)),
      current: messages(content),
    };
  });
  const order = [...now.keys()];
  return changed.map((id) => {
    const status = !before.has(id) ? "added" : !now.has(id) ? "removed" : "changed";
    const targets = translations
      .filter(
        ({ language, old, current }) =>
          !VARIANTS.includes(language) || old.has(id) || current.has(id),
      )
      .map(({ language, path, content, old, current }) => {
        const former = old.get(id)?.text;
        const text = current.get(id)?.text;
        let done;
        if (status === "removed") {
          done = text === undefined;
        } else if (VARIANTS.includes(language)) {
          // A variant may drop its message, which then reads as in English.
          done = text !== former;
        } else {
          done = text !== undefined && text !== former;
        }
        // A missing message goes after the closest one before it in English.
        const previous = order
          .slice(0, Math.max(order.indexOf(id), 0))
          .findLast((other) => current.has(other));
        const line =
          current.get(id)?.line ??
          (previous === undefined
            ? lastLine(content)
            : current.get(previous).line + current.get(previous).text.split("\n").length);
        return { language, path, done, place: `${path}:${line}` };
      });
    return {
      id: `en-US.ftl:${id}`,
      status,
      before: before.get(id)?.text ?? "",
      now: now.get(id)?.text ?? "",
      targets,
    };
  });
}

/** The English units changed since the base, with the state of their translations. */
function changedUnits(base) {
  const files = repository(base);
  const pages = files.pages(GUIDE_DIRECTORY).flatMap((path) => {
    const name = path.slice(GUIDE_DIRECTORY.length + 1);
    const targets = LANGUAGES.map((language) => ({ language, path: `docs/${language}/${name}` }));
    return pageUnits(files, path, targets);
  });
  return [...pages, ...messageUnits(files), ...pageUnits(files, README, README_TARGETS)];
}

/** The lines of a diff between two texts, with two lines of context. */
function diff(before, now) {
  const old = before === "" ? [] : before.split("\n");
  const next = now === "" ? [] : now.split("\n");
  const lines = [];
  let i = 0;
  let j = 0;
  for (const [a, b] of [...commonSubsequence(old, next), [old.length, next.length]]) {
    while (i < a) {
      lines.push(`-${old[i++]}`);
    }
    while (j < b) {
      lines.push(`+${next[j++]}`);
    }
    if (a < old.length) {
      lines.push(` ${old[i++]}`);
      j++;
    }
  }
  const context = 2;
  const shown = lines.map((_, index) =>
    lines
      .slice(Math.max(index - context, 0), index + context + 1)
      .some((line) => !line.startsWith(" ")),
  );
  const out = [];
  lines.forEach((line, index) => {
    if (shown[index]) {
      out.push(line);
    } else if (index === 0 || shown[index - 1]) {
      out.push("...");
    }
  });
  return out;
}

function list(base) {
  const units = changedUnits(base);
  if (units.length === 0) {
    console.log(`No English text changed since ${base}.`);
    return;
  }
  for (const unit of units) {
    console.log(`## ${unit.id} (${unit.status})\n`);
    for (const line of diff(unit.before, unit.now)) {
      console.log(line);
    }
    console.log("");
    for (const target of unit.targets) {
      console.log(`  ${target.language}: ${target.place}`);
    }
    console.log("");
  }
}

function check(base, skipped) {
  const units = changedUnits(base);
  for (const id of skipped) {
    if (!units.some((unit) => unit.id === id)) {
      console.error(`warning: --skip ${id} matches no changed unit`);
    }
  }
  const late = units
    .filter((unit) => !skipped.includes(unit.id))
    .map((unit) => ({ ...unit, targets: unit.targets.filter((target) => !target.done) }))
    .filter((unit) => unit.targets.length > 0);
  if (late.length === 0) {
    console.log(`The translations followed the English texts changed since ${base}.`);
    return;
  }
  for (const unit of late) {
    const places = unit.targets.map((target) => `${target.language} (${target.place})`);
    console.error(`${unit.id} (${unit.status}): not updated in ${places.join(", ")}`);
  }
  console.error(`${late.length} unit(s) left to translate.`);
  process.exitCode = 1;
}

function main(argv) {
  const { values, positionals } = parseArgs({
    args: argv,
    allowPositionals: true,
    options: {
      base: { type: "string", default: DEFAULT_BASE },
      skip: { type: "string", multiple: true, default: [] },
      help: { type: "boolean", short: "h", default: false },
    },
  });
  if (values.help) {
    console.log(USAGE);
    return;
  }
  const [command, ...rest] = positionals;
  if (rest.length > 0) {
    throw new UsageError(`unexpected argument: ${rest[0]}`);
  }
  if (command === "list" && values.skip.length === 0) {
    list(values.base);
  } else if (command === "check") {
    check(values.base, values.skip);
  } else if (command === "list") {
    throw new UsageError("--skip only applies to check");
  } else {
    throw new UsageError(command ? `unknown command: ${command}` : "missing command");
  }
}

try {
  main(process.argv.slice(2));
} catch (error) {
  console.error(`error: ${error.message}`);
  if (error instanceof UsageError || error.code?.startsWith?.("ERR_PARSE_ARGS")) {
    console.error(`\n${USAGE}`);
  }
  process.exitCode = 1;
}
