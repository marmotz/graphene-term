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

  add [--type <type>] [--message <text>]   create a changeset, asking for what is missing
  check --base <ref>                       require a changeset added since <ref>
  release [--as <X.Y.Z>] [--dry-run]       turn the changesets into a version and its changelog
  notes <X.Y.Z>                            print the changelog of a version

types: breaking, feature, change, fix, none`;

const DIRECTORY = ".changeset";
const README = "README.md";
const CHANGELOG = "CHANGELOG.md";
const MANIFEST = "Cargo.toml";
const LOCKFILE = "Cargo.lock";
const PACKAGE = "graphene";
/** Sections of the changelog, in order. */
const SECTIONS = [
  ["breaking", "Breaking changes"],
  ["feature", "Features"],
  ["change", "Changes"],
  ["fix", "Fixes"],
];
const TYPES = [...SECTIONS.map(([type]) => type), "none"];
const SLUG_WORDS = 6;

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

/** Rejects a text that is missing or would break the structure of the changelog. */
function checkText(type, text) {
  if (text === "" && type !== "none") {
    throw new Error("the description is empty (only the type none allows it)");
  }
  const { lines, closed } = markCode(text);
  let previous = "";
  for (const { line, code } of lines) {
    const underlined = previous.trim() !== "" && /^ {0,3}(=+|-+)\s*$/.test(line);
    if (!code && (/^ {0,3}#{1,6}(\s|$)/.test(line) || underlined)) {
      throw new Error(`headings are not allowed in the description: "${line.trim()}"`);
    }
    previous = code ? "" : line;
  }
  if (!closed) {
    throw new Error("a code block of the description is not closed");
  }
}

function parseChangeset(content) {
  const match = content
    .replace(/\r\n/g, "\n")
    .match(/^---\n((?:.*\n)*?)---[ \t]*(?:\n([\s\S]*))?$/);
  if (!match) {
    throw new Error("the file must start with a header between two --- lines");
  }
  let type;
  for (const line of match[1].split("\n").filter((line) => line.trim())) {
    const [, key, value] = line.match(/^([^:]+):(.*)$/) ?? [];
    if (key?.trim() !== "type" || type !== undefined) {
      throw new Error(`unexpected header line "${line}" (expected a single type: <type>)`);
    }
    type = value.trim();
  }
  if (type === undefined) {
    throw new Error("the header has no type");
  }
  checkType(type);
  const text = (match[2] ?? "").trim();
  checkText(type, text);
  return { type, text };
}

/** Whether a path relative to the repository is a changeset. */
function isChangesetPath(path) {
  const [directory, name, ...rest] = path.split("/");
  return (
    directory === DIRECTORY && rest.length === 0 && name?.endsWith(".md") && name !== README
  );
}

/** Reads every changeset; one error lists all the invalid files. */
function readChangesets(root) {
  const directory = join(root, DIRECTORY);
  const names = existsSync(directory) ? readdirSync(directory).sort() : [];
  const changesets = [];
  const errors = [];
  for (const path of names.map((name) => `${DIRECTORY}/${name}`).filter(isChangesetPath)) {
    try {
      changesets.push({ path, ...parseChangeset(readFileSync(join(root, path), "utf8")) });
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
  if (major > 0 && types.has("breaking")) {
    return `${major + 1}.0.0`;
  }
  if (types.has("breaking") || types.has("feature")) {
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

/** When a changeset was added, and the link to its pull request or commit. */
function origin(root, repository, path) {
  // A file that is not committed may reuse the name of an older one.
  if (!git(root, "ls-tree", "--name-only", "HEAD", "--", path)) {
    return { date: Infinity, link: "" };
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
  const link = pullRequest
    ? `([#${pullRequest}](${repository}/pull/${pullRequest}))`
    : `([${commit.slice(0, 7)}](${repository}/commit/${commit}))`;
  return { date: Number(date), link };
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

/** The changelog of a version, without its title. */
function renderSections(root, repository, changes) {
  const entries = changes
    .map((change) => ({ ...change, ...origin(root, repository, change.path) }))
    .sort((a, b) => (a.date === b.date ? 0 : a.date - b.date) || (a.path < b.path ? -1 : 1));
  return SECTIONS.flatMap(([type, title]) => {
    const items = entries
      .filter((entry) => entry.type === type)
      .map((entry) => listItem(entry.text, entry.link));
    return items.length > 0 ? [`### ${title}\n\n${items.join("\n")}\n`] : [];
  }).join("\n");
}

/** The version of a `## X.Y.Z - date` line of the changelog. */
function titleVersion({ line, code }) {
  return code ? undefined : line.match(/^## (\S+)/)?.[1];
}

/** Puts a version above the previous ones. */
function insertVersion(changelog, version, section) {
  const { lines } = markCode(changelog);
  if (lines.some((line) => titleVersion(line) === version)) {
    throw new Error(`${CHANGELOG}: the version ${version} already exists`);
  }
  const found = lines.findIndex(({ line, code }) => !code && line.startsWith("## "));
  const index = found === -1 ? lines.length : found;
  const join = (part) => part.map(({ line }) => line).join("\n");
  const intro = join(lines.slice(0, index)).trimEnd();
  const previous = join(lines.slice(index));
  return `${intro}\n\n${section}${previous ? `\n${previous}` : ""}`;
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
  let name = `${slug}.md`;
  for (let index = 2; taken.has(name); index += 1) {
    name = `${slug}-${index}.md`;
  }
  return name;
}

/** Asks for the values that are not given on the command line. */
async function askMissing({ type, message }) {
  const missing = [];
  if (type === undefined) {
    missing.push("--type");
  }
  if (message === undefined && type !== "none") {
    missing.push("--message");
  }
  if (missing.length === 0) {
    return { type, message: message ?? "" };
  }
  if (!process.stdin.isTTY || !process.stdout.isTTY) {
    throw new Error(`missing ${missing.join(" and ")} (no terminal to ask for it)`);
  }

  const terminal = createInterface({ input: process.stdin, output: process.stdout });
  const closed = once(terminal, "close").then(() => {
    throw new Error("cancelled");
  });
  // Closing the interface at the end also settles it, after the race.
  closed.catch(() => {});
  const ask = (question) => Promise.race([terminal.question(question), closed]);
  try {
    while (type === undefined) {
      const answer = (await ask(`Type (${TYPES.join(", ")}): `)).trim();
      if (TYPES.includes(answer)) {
        type = answer;
      }
    }
    while (message === undefined) {
      const optional = type === "none";
      const answer = await ask(
        optional ? "Reason (optional): " : "Description, in English, for the users: ",
      );
      if (answer.trim() || optional) {
        message = answer;
      }
    }
  } finally {
    terminal.close();
  }
  return { type, message };
}

async function add(args) {
  const { values } = parseArgs({
    args,
    options: { type: { type: "string" }, message: { type: "string" } },
  });
  if (values.type !== undefined) {
    checkType(values.type);
  }
  const root = repositoryRoot();
  const { type, message } = await askMissing(values);
  const text = message.replace(/\r\n/g, "\n").trim();
  checkText(type, text);

  mkdirSync(join(root, DIRECTORY), { recursive: true });
  const path = `${DIRECTORY}/${fileName(root, type, text)}`;
  const body = text ? `\n${text}\n` : "";
  writeFileSync(join(root, path), `---\ntype: ${type}\n---\n${body}`, { flag: "wx" });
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
    options: { as: { type: "string" }, "dry-run": { type: "boolean" } },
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
  const repository = packageField(manifest, "repository").replace(/(\.git)?\/*$/, "");
  const date = new Date().toISOString().slice(0, 10);
  const section = `## ${version} - ${date}\n\n${renderSections(root, repository, changes)}`;

  // Everything is computed before the first write: an error changes no file.
  const changelog = existsSync(join(root, CHANGELOG)) ? read(CHANGELOG) : "# Changelog\n";
  const table = manifest.match(PACKAGE_TABLE)[0];
  const files = {
    [CHANGELOG]: insertVersion(changelog, version, section),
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

function notes(args) {
  const { positionals } = parseArgs({ args, allowPositionals: true });
  if (positionals.length !== 1) {
    throw new Error("notes needs one version: notes <X.Y.Z>");
  }
  const [version] = positionals;
  parseVersion(version);
  const path = join(repositoryRoot(), CHANGELOG);
  const { lines } = markCode(existsSync(path) ? readFileSync(path, "utf8") : "");
  const start = lines.findIndex((line) => titleVersion(line) === version);
  if (start === -1) {
    throw new Error(`${CHANGELOG}: no version ${version}`);
  }
  const rest = lines.slice(start + 1);
  const end = rest.findIndex(({ line, code }) => !code && line.startsWith("## "));
  const text = rest
    .slice(0, end === -1 ? rest.length : end)
    // The version is the title of the release: its sections move up one level.
    .map(({ line, code }) => (!code && line.startsWith("### ") ? line.slice(1) : line))
    .join("\n")
    .trim();
  if (!text) {
    throw new Error(`${CHANGELOG}: the version ${version} is empty`);
  }
  console.log(text);
}

const COMMANDS = { add, check, release, notes };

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
