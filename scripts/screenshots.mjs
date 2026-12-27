#!/usr/bin/env node
// Capture the screenshots of the site and the README: the real Graphene window, with a
// fixed demo scenario, in each language, in the dark and the light theme.
//
// Linux on X11 only. Node.js 22 or later, standard library only, plus `xdotool` and
// ImageMagick `import`. Each instance runs with its own temporary HOME and XDG folders,
// so it sees nothing of the user's configuration, session or background process.

import { execFile, spawn, spawnSync } from "node:child_process";
import {
  accessSync,
  chmodSync,
  constants,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { parseArgs, promisify } from "node:util";

/** The folder name of each language of the site, and the one of `config.toml`. */
const LANGUAGES = { en: "en-US", fr: "fr", es: "es", de: "de", it: "it" };
const THEMES = { dark: "graphene-night", light: "graphene-day" };
/** In the order they are captured: each one starts from the previous one. */
const SCENES = ["overview", "structured", "palette", "settings"];

const USAGE = `usage: node scripts/screenshots.mjs [--out <dir>] [--languages <list>]

Writes <dir>/<language>/<scene>-<dark|light>.png (default <dir>:
site/src/assets/screenshots), for the scenes ${SCENES.join(", ")}.
<list> is comma separated, among ${Object.keys(LANGUAGES).join(",")} (all by default); it must
hold en, the fallback of the others. The language folders of <dir> are replaced.
Needs an X11 session, xdotool and ImageMagick (import). Do not touch the keyboard nor
the mouse while it runs.`;

const REPOSITORY = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUTPUT = join(REPOSITORY, "site", "src", "assets", "screenshots");
const LAYOUT = "demo";
const PROJECT = "aurora";
const PROMPT = "❯";
const WINDOW = { width: 1200, height: 720 };
const TIMEOUT_MS = 30_000;
/** Time left to the window to draw what it just received. The tests, whose window
 * draws nothing, shorten it. */
const SETTLE_MS = Number(process.env.GRAPHENE_SCREENSHOTS_SETTLE_MS || 1_500);

/** The commands typed in the left pane (`main`) and in the right one (`side`). The
 * first block of `main` is folded. */
const SCENARIO = {
  fold: "./build.sh",
  main: ["ls", "./test.sh"],
  side: ["cat src/main.rs", "ls src"],
  structured: "cat forecast.json",
};

const FILES = {
  ".bashrc": `unset PROMPT_COMMAND
PS1='\\[\\e[1;34m\\]\\w\\[\\e[0m\\] ${PROMPT} '
HISTFILE=/dev/null
`,
  ".bash_profile": ". ~/.bashrc\n",
  [`${PROJECT}/README.md`]: "# Aurora\n",
  [`${PROJECT}/Cargo.toml`]: '[package]\nname = "aurora"\nversion = "0.3.0"\n',
  [`${PROJECT}/src/main.rs`]: `fn main() {
    let forecast = forecast::load("oslo");
    for day in forecast.days() {
        println!("{day}");
    }
}
`,
  [`${PROJECT}/src/forecast.rs`]: "pub fn load(city: &str) {}\n",
  [`${PROJECT}/src/sky.rs`]: "pub struct Sky;\n",
  [`${PROJECT}/forecast.json`]: `${JSON.stringify(
    {
      city: "Oslo",
      updated: "2026-01-15T06:00:00Z",
      units: { temperature: "celsius", wind: "m/s" },
      days: [
        { day: "Monday", min: -7, max: -2, sky: "clear", aurora: true },
        { day: "Tuesday", min: -5, max: 0, sky: "snow", aurora: false },
        { day: "Wednesday", min: -9, max: -4, sky: "clear", aurora: true },
      ],
    },
    null,
    2,
  )}\n`,
  [`${PROJECT}/build.sh`]: `#!/bin/sh
for crate in libc memchr serde tokio tracing clap reqwest chrono uuid aurora; do
    printf '\\033[1;32m   Compiling\\033[0m %s\\n' "$crate"
done
printf '\\033[1;32m    Finished\\033[0m release profile in 4.2s\\n'
`,
  [`${PROJECT}/test.sh`]: `#!/bin/sh
printf 'running 3 tests\\n'
printf 'test forecast::parses_a_week ... \\033[32mok\\033[0m\\n'
printf 'test forecast::reads_the_city ... \\033[32mok\\033[0m\\n'
printf 'test sky::draws_the_aurora ... \\033[31mFAILED\\033[0m\\n\\n'
printf 'test result: \\033[31mFAILED\\033[0m. 2 passed; 1 failed\\n'
exit 1
`,
};

const LAYOUT_TOML = `[[tab]]
title = "${PROJECT}"
active = true

[tab.split]
direction = "right"
ratio = 0.58

[tab.split.first]
cwd = "~/${PROJECT}"
focus = true

[tab.split.second]
cwd = "~/${PROJECT}"

[[tab]]
title = "server"
[tab.pane]
cwd = "~/${PROJECT}"
`;

function configToml(language, theme) {
  return `language = "${language}"

[window]
width = ${WINDOW.width}
height = ${WINDOW.height}
on_close = "stop"

[theme]
name = "${theme}"

[help]
tips = false

[updates]
check = false
whats_new = false

[notifications]
program = false
command_finished = false
`;
}

function onPath(name) {
  return (process.env.PATH ?? "").split(delimiter).some((directory) => {
    try {
      accessSync(join(directory, name), constants.X_OK);
      return true;
    } catch {
      return false;
    }
  });
}

function checkRequirements() {
  if (process.platform !== "linux") {
    throw new Error("the screenshots are captured on Linux with X11 only");
  }
  if (!process.env.DISPLAY) {
    throw new Error("DISPLAY is not set: run this from an X11 session");
  }
  for (const program of ["xdotool", "import"]) {
    if (!onPath(program)) {
      throw new Error(`${program} not found: install xdotool and ImageMagick`);
    }
  }
}

function build() {
  // The images show the version of a release, without the stamp of a development build.
  const { status, error } = spawnSync("cargo", ["build", "--release", "--bin", "graphene"], {
    env: { ...process.env, GRAPHENE_CHANNEL: "stable" },
    cwd: REPOSITORY,
    stdio: "inherit",
  });
  if (status !== 0) {
    throw new Error(`cargo build --release failed (${error?.message ?? `exit code ${status}`})`);
  }
  const target = resolve(REPOSITORY, process.env.CARGO_TARGET_DIR || "target");
  const binary = join(target, "release", "graphene");
  if (!existsSync(binary)) {
    throw new Error(`${binary} not found after the build`);
  }
  return binary;
}

async function run(program, args, env = process.env) {
  const { stdout } = await promisify(execFile)(program, args, { env, timeout: TIMEOUT_MS });
  return stdout;
}

/** Retries `probe` until it returns something else than `undefined`. */
async function waitFor(what, probe) {
  const deadline = Date.now() + TIMEOUT_MS;
  let failure;
  while (Date.now() < deadline) {
    try {
      const value = await probe();
      if (value !== undefined) {
        return value;
      }
    } catch (error) {
      failure = error;
    }
    await sleep(100);
  }
  throw new Error(`timed out waiting for ${what}${failure ? `: ${failure.message}` : ""}`);
}

/** A temporary HOME, its XDG folders and the environment of an instance using them. */
function createSandbox(language, theme) {
  const root = mkdtempSync(join(tmpdir(), "graphene-shot-"));
  const home = join(root, "home");
  const folders = {
    HOME: home,
    XDG_CONFIG_HOME: join(root, "config"),
    XDG_STATE_HOME: join(root, "state"),
    XDG_RUNTIME_DIR: join(root, "run"),
    XDG_DATA_HOME: join(root, "data"),
    XDG_CACHE_HOME: join(root, "cache"),
  };
  for (const folder of Object.values(folders)) {
    mkdirSync(folder, { recursive: true });
  }
  chmodSync(folders.XDG_RUNTIME_DIR, 0o700);
  for (const [name, content] of Object.entries(FILES)) {
    const path = join(home, name);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, content);
    if (name.endsWith(".sh")) {
      chmodSync(path, 0o755);
    }
  }
  const config = join(folders.XDG_CONFIG_HOME, "graphene");
  mkdirSync(join(config, "layouts"), { recursive: true });
  writeFileSync(join(config, "config.toml"), configToml(language, theme));
  writeFileSync(join(config, "layouts", `${LAYOUT}.toml`), LAYOUT_TOML);

  // Built from scratch: nothing of the user's session must reach the instance. The
  // unusable bus address keeps it away from the desktop's notifications and tray.
  const env = {
    ...folders,
    PATH: process.env.PATH ?? "",
    DISPLAY: process.env.DISPLAY,
    XAUTHORITY: process.env.XAUTHORITY || join(process.env.HOME ?? "", ".Xauthority"),
    DBUS_SESSION_BUS_ADDRESS: `unix:path=${join(root, "no-bus")}`,
    SHELL: "/bin/bash",
    USER: "demo",
    LOGNAME: "demo",
    LANG: "C.UTF-8",
    LC_ALL: "C.UTF-8",
  };
  return { root, env };
}

/** The processes running in a sandbox: the window, its background process, which left
 * our process tree, and their programs. Only they have its runtime folder. */
function processesOf({ env }) {
  const marker = `XDG_RUNTIME_DIR=${env.XDG_RUNTIME_DIR}`;
  return readdirSync("/proc")
    .filter((name) => /^\d+$/.test(name))
    .map(Number)
    .filter((pid) => {
      try {
        return readFileSync(`/proc/${pid}/environ`, "utf8").split("\0").includes(marker);
      } catch {
        // Ended meanwhile, or of another user.
        return false;
      }
    });
}

function signal(pids, name) {
  for (const pid of pids) {
    try {
      process.kill(pid, name);
    } catch {
      // Already ended.
    }
  }
}

async function destroySandbox(sandbox) {
  signal(processesOf(sandbox), "SIGTERM");
  for (let tries = 0; tries < 30 && processesOf(sandbox).length > 0; tries += 1) {
    await sleep(100);
  }
  signal(processesOf(sandbox), "SIGKILL");
  rmSync(sandbox.root, { recursive: true, force: true, maxRetries: 5 });
}

/** Plays the scenario in the window of `child`, capturing each scene into the file
 * `target` gives for it. */
async function play(binary, sandbox, child, target) {
  const ctl = (...args) => run(binary, ["ctl", ...args], sandbox.env);
  const windowId = await waitFor("the window", async () => {
    if (child.exitCode !== null) {
      throw new Error(`graphene ended with the exit code ${child.exitCode}`);
    }
    // By process id: a search by class would also find the windows of the user.
    const found = await run("xdotool", ["search", "--onlyvisible", "--pid", String(child.pid)]);
    return found.trim().split("\n")[0] || undefined;
  });
  const [main, side] = await waitFor("the panes of the layout", async () => {
    const { windows } = JSON.parse(await ctl("list", "--json"));
    const panes = windows[0]?.tabs[0]?.panes;
    return panes?.length === 2 ? panes.map((pane) => pane.id) : undefined;
  });
  for (const pane of [main, side]) {
    await waitFor("the shell prompt", async () =>
      (await ctl("get-text", "--pane", pane)).includes(PROMPT) ? true : undefined,
    );
  }

  const type = async (pane, command) => {
    await ctl("send-text", "--pane", pane, `${command}\n`);
    await waitFor(`the end of ${command}`, async () => {
      const block = JSON.parse(await ctl("get-text", "--pane", pane, "--block", "1", "--json"));
      return block.command === command ? true : undefined;
    });
  };
  const activate = async () => {
    await run("xdotool", ["windowactivate", "--sync", windowId]);
    await run("xdotool", ["windowraise", windowId]);
    await sleep(SETTLE_MS);
    const active = (await run("xdotool", ["getactivewindow"])).trim();
    if (active !== windowId) {
      throw new Error("the Graphene window lost the focus: do not use the desktop meanwhile");
    }
  };

  // A shortcut of the window, not of the program: only the keyboard reaches it.
  const press = async (keys) => {
    await activate();
    await run("xdotool", ["key", "--clearmodifiers", keys]);
  };
  const capture = async (scene) => {
    // Raised right before: `import` would capture what covers the window.
    await activate();
    const file = target(scene);
    await run("import", ["-window", windowId, "-strip", `png:${file}`]);
    if (!existsSync(file) || statSync(file).size === 0) {
      throw new Error("import wrote no image");
    }
  };

  await type(main, SCENARIO.fold);
  await press("ctrl+shift+z");
  for (const command of SCENARIO.main) {
    await type(main, command);
  }
  for (const command of SCENARIO.side) {
    await type(side, command);
  }
  await capture("overview");

  await type(main, SCENARIO.structured);
  await press("ctrl+shift+j");
  await capture("structured");

  await press("ctrl+shift+p");
  await capture("palette");
  await press("Escape");

  // Last: it leaves the panes. A new window opens it on the theme section, so no
  // translated text has to be found.
  await press("ctrl+comma");
  await capture("settings");
}

/** The languages of a comma separated `list`, all of them without one. */
function parseLanguages(list) {
  const known = Object.keys(LANGUAGES);
  if (list === undefined) {
    return known;
  }
  const languages = [...new Set(list.split(",").map((name) => name.trim()))];
  const unknown = languages.find((name) => !known.includes(name));
  if (unknown !== undefined) {
    throw new Error(`unknown language "${unknown}": expected ${known.join(", ")}`);
  }
  if (!languages.includes("en")) {
    throw new Error("--languages must hold en, shown when a language has no image");
  }
  return languages;
}

/** Replaces the language folders of `out` with those of `staging`, so no image of a
 * previous capture stays. Other files of `out` are left alone. */
function install(staging, out, languages) {
  for (const language of Object.keys(LANGUAGES)) {
    rmSync(join(out, language), { recursive: true, force: true });
  }
  for (const language of languages) {
    cpSync(join(staging, language), join(out, language), { recursive: true });
    console.log(`wrote ${join(out, language)}`);
  }
}

async function main() {
  const { values } = parseArgs({
    options: {
      out: { type: "string" },
      languages: { type: "string" },
      help: { type: "boolean", short: "h" },
    },
  });
  if (values.help) {
    console.log(USAGE);
    return;
  }
  const out = values.out ? resolve(values.out) : OUTPUT;
  const languages = parseLanguages(values.languages);
  checkRequirements();
  const binary = build();

  const staging = mkdtempSync(join(tmpdir(), "graphene-shots-"));
  let sandbox;
  const interrupt = () => {
    if (sandbox) {
      signal(processesOf(sandbox), "SIGKILL");
      rmSync(sandbox.root, { recursive: true, force: true });
    }
    rmSync(staging, { recursive: true, force: true });
    process.exit(130);
  };
  process.on("SIGINT", interrupt);
  process.on("SIGTERM", interrupt);
  try {
    const started = Date.now();
    for (const language of languages) {
      mkdirSync(join(staging, language));
      for (const [appearance, theme] of Object.entries(THEMES)) {
        sandbox = createSandbox(LANGUAGES[language], theme);
        try {
          const child = spawn(binary, ["--layout", LAYOUT], {
            cwd: sandbox.env.HOME,
            env: sandbox.env,
            stdio: ["ignore", "ignore", "inherit"],
          });
          const failed = new Promise((_, reject) => child.on("error", reject));
          const target = (scene) => join(staging, language, `${scene}-${appearance}.png`);
          await Promise.race([play(binary, sandbox, child, target), failed]);
        } finally {
          await destroySandbox(sandbox);
        }
      }
    }
    mkdirSync(out, { recursive: true });
    install(staging, out, languages);
    const images = languages.length * Object.keys(THEMES).length * SCENES.length;
    const seconds = Math.round((Date.now() - started) / 1000);
    console.log(`captured ${images} images in ${seconds} s`);
  } finally {
    rmSync(staging, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(`screenshots: ${error.message}`);
  process.exitCode = 1;
});
