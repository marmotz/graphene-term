#!/usr/bin/env node
// Prepare a release: screenshots, version and changelog. Stops before the commit: commit,
// merge, tag, push and the launch of the workflow stay manual (see docs/Release.md).
//
// Node.js 22 or later, standard library only. Works on the repository that holds it, with
// scripts/changeset.mjs and scripts/screenshots.mjs.

import { execFileSync } from "node:child_process";
import { cpSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const USAGE = `usage: node scripts/release.mjs [--as <X.Y.Z>] [--dry-run] [--no-screenshots]
                               [--languages <list>]

Captures the screenshots, turns the changesets into a version and its changelog, then
replaces the screenshots of the site. Nothing is committed.

  --as <X.Y.Z>      release this version instead of the one the changesets give
  --dry-run         only show the version and its section of the changelog
  --no-screenshots  keep the current images
  --languages       passed to scripts/screenshots.mjs (en by default)`;

const REPOSITORY = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const CHANGESET = join(REPOSITORY, "scripts", "changeset.mjs");
const SCREENSHOTS = join(REPOSITORY, "scripts", "screenshots.mjs");
const IMAGES = join(REPOSITORY, "site", "src", "assets", "screenshots");
/** The language folders that scripts/screenshots.mjs writes. */
const LANGUAGES = ["en", "fr", "es", "de", "it"];

/** Runs a script of the repository, which reports its own errors. Returns its output
 * when `stdout` is `"pipe"`. */
function run(script, args, { stdout = "inherit", env = process.env } = {}) {
  return execFileSync(process.execPath, [script, ...args], {
    cwd: REPOSITORY,
    env,
    encoding: "utf8",
    stdio: ["inherit", stdout, "inherit"],
  });
}

function checkCleanTree() {
  const status = execFileSync("git", ["status", "--porcelain", "--untracked-files=normal"], {
    cwd: REPOSITORY,
    encoding: "utf8",
  });
  if (status !== "") {
    throw new Error(`the working tree is not clean, commit or stash first:\n${status.trimEnd()}`);
  }
}

/** The version that the release will have. Also reports, before the long capture, what
 * would make the release fail. */
function nextVersion(args) {
  const output = run(CHANGESET, ["release", "--dry-run", ...args], { stdout: "pipe" });
  const version = output.match(/^\S+ -> (\S+) \(dry run/)?.[1];
  if (!version) {
    throw new Error(`unexpected output of changeset.mjs:\n${output}`);
  }
  return version;
}

/** Captures into `out`. The binary shows `version`, which Cargo.toml does not hold yet. */
function capture(out, version, languages) {
  const args = ["--out", out];
  if (languages !== undefined) {
    args.push("--languages", languages);
  }
  // Ctrl+C reaches the capture too: it stops, and this script lives long enough to
  // remove the temporary folder.
  const ignore = () => {};
  process.on("SIGINT", ignore);
  try {
    run(SCREENSHOTS, args, { env: { ...process.env, GRAPHENE_RELEASE_VERSION: version } });
  } catch {
    throw new Error("the capture failed: nothing is released (--no-screenshots skips it)");
  } finally {
    process.off("SIGINT", ignore);
  }
}

/** Replaces the language folders of the site with the captured ones: a language that was
 * not captured loses its folder. The image of the themes is replaced too. */
function installImages(staging) {
  try {
    cpSync(join(staging, "themes.png"), join(IMAGES, "themes.png"));
  } catch (error) {
    // Not captured.
    if (error.code !== "ENOENT") {
      throw error;
    }
  }
  for (const language of LANGUAGES) {
    const target = join(IMAGES, language);
    rmSync(target, { recursive: true, force: true });
    try {
      cpSync(join(staging, language), target, { recursive: true });
    } catch (error) {
      // Not captured.
      if (error.code !== "ENOENT") {
        throw error;
      }
    }
  }
}

function remainingCommands(version, captured) {
  const review = captured
    ? "Check the changelog and the images of site/src/assets/screenshots/"
    : "Check the changelog";
  return `
Write the summary of the version with the release-notes skill of Claude Code
(/release-notes ${version}), and proofread it: the release workflow refuses a version
without summary.

${review}, then:

  git add -A && git commit -m "Bump to v${version}"
  git tag v${version}
  git push && git push --tags
  git switch develop
  git merge main
  git push

and launch the workflow on the tag v${version}:
https://github.com/marmotz/graphene-term/actions/workflows/release.yml`;
}

function main() {
  const { values } = parseArgs({
    options: {
      as: { type: "string" },
      "dry-run": { type: "boolean" },
      "no-screenshots": { type: "boolean" },
      languages: { type: "string" },
      help: { type: "boolean", short: "h" },
    },
  });
  if (values.help) {
    console.log(USAGE);
    return;
  }
  const as = values.as === undefined ? [] : ["--as", values.as];
  if (values["dry-run"]) {
    run(CHANGESET, ["release", "--dry-run", ...as]);
    return;
  }
  checkCleanTree();
  const version = nextVersion(as);
  const captured = !values["no-screenshots"];
  const staging = mkdtempSync(join(tmpdir(), "graphene-release-"));
  try {
    if (captured) {
      capture(staging, version, values.languages);
    }
    run(CHANGESET, ["release", "--as", version]);
    if (captured) {
      installImages(staging);
    }
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
  console.log(remainingCommands(version, captured));
}

try {
  main();
} catch (error) {
  // A failed script has already said what went wrong.
  console.error(error.status === undefined ? `release: ${error.message}` : "release: stopped");
  process.exitCode = 1;
}
