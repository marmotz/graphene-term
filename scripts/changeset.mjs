#!/usr/bin/env node
// Track user-visible changes as one file per change (see .changeset/README.md).
//
// Node.js 22 or later, standard library only. Works on the git repository of the current
// directory.

import { execFileSync } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { createInterface } from "node:readline/promises";
import { parseArgs } from "node:util";

const USAGE = `usage: node scripts/changeset.mjs <command>

  add [--type <type>] [--message <text>]   create a changeset, asking for what is missing
  check --base <ref>                       require a changeset added since <ref>

types: breaking, feature, change, fix, none`;

const DIRECTORY = ".changeset";
const README = "README.md";
const TYPES = ["breaking", "feature", "change", "fix", "none"];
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

/** Rejects a text that is missing or would break the structure of the changelog. */
function checkText(type, text) {
  if (text === "" && type !== "none") {
    throw new Error("the description is empty (only the type none allows it)");
  }
  let fence = null;
  let previous = "";
  for (const line of text.split("\n")) {
    const marker = line.match(/^\s*(`{3,}|~{3,})(.*)$/);
    if (fence) {
      const closes =
        marker?.[1][0] === fence[0] && marker[1].length >= fence.length && !marker[2].trim();
      if (closes) {
        fence = null;
      }
      previous = "";
      continue;
    }
    if (marker) {
      fence = marker[1];
      continue;
    }
    const underlined = previous.trim() !== "" && /^ {0,3}(=+|-+)\s*$/.test(line);
    if (/^ {0,3}#{1,6}(\s|$)/.test(line) || underlined) {
      throw new Error(`headings are not allowed in the description: "${line.trim()}"`);
    }
    previous = line;
  }
  if (fence) {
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

/** The version of the [package] table of a Cargo.toml. */
function packageVersion(manifest) {
  const table = manifest.match(/^\[package\][ \t]*\r?\n((?:(?!\[).*\n?)*)/m)?.[1];
  const version = table?.match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  if (!version) {
    throw new Error("Cargo.toml: no version in [package]");
  }
  return version;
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

  const version = packageVersion(readFileSync(join(root, "Cargo.toml"), "utf8"));
  if (version !== packageVersion(git(root, "show", `${base}:Cargo.toml`))) {
    console.log(`Release of version ${version}: no changeset needed`);
    return;
  }
  throw new Error(`no changeset added since ${values.base}. Describe the change for the users:

  node scripts/changeset.mjs add

or, when it has no effect for them (internal documentation, CI, refactoring):

  node scripts/changeset.mjs add --type none`);
}

const COMMANDS = { add, check };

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
