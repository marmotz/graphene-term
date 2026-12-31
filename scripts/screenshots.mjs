#!/usr/bin/env node
// Capture the screenshots of the site and the README: the real Graphene window, with a
// fixed demo scenario, in each language, in the dark and the light theme.
//
// Linux on X11 only. Node.js 22 or later, standard library only, plus `xdotool` and
// ImageMagick `import`, `tmux` and `bwrap`, which gives the instance the user and the
// machine name of the demo. Each instance runs with its own temporary HOME and XDG folders,
// so it sees nothing of the user's configuration, session or background process.

import { execFile, spawn, spawnSync } from "node:child_process";
import {
  accessSync,
  appendFileSync,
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
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { delimiter, dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { parseArgs, promisify } from "node:util";

/** The folder name of each language of the site, and the one of `config.toml`. */
const LANGUAGES = { en: "en-US", fr: "fr", es: "es", de: "de", it: "it" };
const THEMES = { dark: "graphene-night", light: "graphene-day" };
/** In the order they are captured: each one starts from the previous one. */
const SCENES = [
  "overview",
  "structured",
  "palette",
  "settings",
  "command-blocks",
  "prompt-editor",
  "tabs-and-panes",
  "persistence",
  "ssh",
  "profiles-and-layouts",
  "tmux",
  "remote-control",
  "assistant",
];

/** The image of every built-in theme, in English only, at the root of the output. */
const THEMES_IMAGE = "themes.png";
const THEMES_LAYOUT = "themes";
/** Small enough for the image of all of them to stay readable. */
const THEMES_WINDOW = { width: 720, height: 300 };
const THEMES_COLUMNS = 4;

const USAGE = `usage: node scripts/screenshots.mjs [--out <dir>] [--languages <list>]
                                  [--themes-only]

Writes <dir>/<language>/<scene>-<dark|light>.png (default <dir>:
site/src/assets/screenshots), for the scenes ${SCENES.join(", ")},
and <dir>/themes.png, one capture of each built-in theme. --themes-only writes that image
alone and leaves the others.
<list> is comma separated, among ${Object.keys(LANGUAGES).join(",")} (en by default); it must
hold en, shown for the languages without images. The language folders of <dir> are replaced.
Needs an X11 session, xdotool, ImageMagick (import, montage), tmux and bwrap. Do not touch the keyboard nor
the mouse while it runs.`;

const REPOSITORY = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const OUTPUT = join(REPOSITORY, "site", "src", "assets", "screenshots");
const LAYOUT = "demo";
const PROJECT = "graphene";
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

/** What the fake model of the assistant scene answers to the failed test, by the
 * `language` of the instance. */
const ANSWERS = {
  "en-US": "The test `sky::draws_the_sky` fails. Run it alone to see its assertion:",
  fr: "Le test `sky::draws_the_sky` échoue. Lancez-le seul pour voir son assertion :",
  es: "La prueba `sky::draws_the_sky` falla. Ejecútela sola para ver su aserción:",
  de: "Der Test `sky::draws_the_sky` schlägt fehl. Führen Sie ihn einzeln aus:",
  it: "Il test `sky::draws_the_sky` fallisce. Eseguilo da solo per vedere l'asserzione:",
};
const SUGGESTION = "\n\n```sh\ncargo test sky::draws_the_sky -- --nocapture\n```\n";

/** The profiles of the profiles scene and the background of their panes. */
const PROFILES = {
  development: { dark: "#10271c", light: "#e2f4e8" },
  staging: { dark: "#2a2410", light: "#f8f0d6" },
  production: { dark: "#33141a", light: "#fbe3e6" },
};

/** The layouts of the scenes which show several panes. */
const LAYOUTS = {
  workspace: `[[tab]]
title = "api"
active = true
[tab.split]
direction = "right"
ratio = 0.55
[tab.split.first]
cwd = "~/${PROJECT}"
command = ["cat", "src/main.rs"]
focus = true
[tab.split.second.split]
direction = "down"
[tab.split.second.split.first]
cwd = "~/${PROJECT}"
command = ["./test.sh"]
[tab.split.second.split.second]
cwd = "~/${PROJECT}"
command = ["./build.sh"]

[[tab]]
title = "web"
[tab.pane]
cwd = "~/${PROJECT}"

[[tab]]
title = "logs"
[tab.pane]
cwd = "~/${PROJECT}"
`,
  deploy: `[[tab]]
title = "deploy"
active = true
[tab.split]
direction = "right"
ratio = 0.34
[tab.split.first]
profile = "development"
command = ["echo", "development"]
[tab.split.second.split]
direction = "right"
[tab.split.second.split.first]
profile = "staging"
command = ["echo", "staging"]
[tab.split.second.split.second]
profile = "production"
command = ["echo", "production"]
`,
};

/** The `ssh` of the SSH scene: no network, the "host" is a folder of the sandbox. */
const FAKE_SSH = `#!/bin/sh
if [ "$1" = -G ]; then
    printf 'user ada\\nhostname web-01\\n'
    exit 0
fi
for last; do :; done
host=$(dirname "$HOME")/remote
cd "$host" && HOME=$host XDG_CACHE_HOME=$host/.cache SHELL=/bin/bash exec sh -c "$last"
`;

const FILES = {
  ".bashrc": `unset PROMPT_COMMAND
PS1='\\[\\e[1;34m\\]\\w\\[\\e[0m\\] ${PROMPT} '
HISTFILE=/dev/null
`,
  ".bash_profile": ". ~/.bashrc\n",
  [`${PROJECT}/README.md`]: "# Graphene\n",
  [`${PROJECT}/Cargo.toml`]: '[package]\nname = "graphene"\nversion = "0.3.0"\n',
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
        { day: "Monday", min: -7, max: -2, sky: "clear", frost: true },
        { day: "Tuesday", min: -5, max: 0, sky: "snow", frost: false },
        { day: "Wednesday", min: -9, max: -4, sky: "clear", frost: true },
      ],
    },
    null,
    2,
  )}\n`,
  [`${PROJECT}/build.sh`]: `#!/bin/sh
for crate in libc memchr serde tokio tracing clap reqwest chrono uuid graphene; do
    printf '\\033[1;32m   Compiling\\033[0m %s\\n' "$crate"
done
printf '\\033[1;32m    Finished\\033[0m release profile in 4.2s\\n'
`,
  [`${PROJECT}/serve.sh`]: `#!/bin/sh
printf 'listening on http://localhost:8080\\n'
printf 'GET /forecast 200 12ms\\nGET /forecast 200 9ms\\n'
exec sleep 600
`,
  [`${PROJECT}/test.sh`]: `#!/bin/sh
printf 'running 3 tests\\n'
printf 'test forecast::parses_a_week ... \\033[32mok\\033[0m\\n'
printf 'test forecast::reads_the_city ... \\033[32mok\\033[0m\\n'
printf 'test sky::draws_the_sky ... \\033[31mFAILED\\033[0m\\n\\n'
printf 'test result: \\033[31mFAILED\\033[0m. 2 passed; 1 failed\\n'
exit 1
`,
};

/** Shows the colors of the theme in the window of the themes image. */
const COLORS = `#!/bin/sh
printf 'normal \\033[1mbold\\033[0m \\033[2mdim\\033[0m \\033[7mreverse\\033[0m\\n'
for i in 0 1 2 3 4 5 6 7; do printf '\\033[3%smcolor%s\\033[0m ' $i $i; done
printf '\\n'
for i in 0 1 2 3 4 5 6 7; do printf '\\033[9%smbright%s\\033[0m ' $i $i; done
printf '\\n'
`;

const THEMES_LAYOUT_TOML = `[[tab]]
title = "${PROJECT}"
[tab.pane]
cwd = "~/${PROJECT}"
`;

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

function configToml(language, theme, size = WINDOW) {
  return `language = "${language}"

[window]
width = ${size.width}
height = ${size.height}
on_close = "ask"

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
  for (const program of ["xdotool", "import", "montage", "tmux", "bwrap"]) {
    if (!onPath(program)) {
      throw new Error(`${program} not found: install xdotool, ImageMagick, tmux and bubblewrap`);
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

/** The entries of the X authority `file`, made valid on any machine name: the instance
 * sees the one of the demo, and the cookie is looked up by name. */
function anyHostAuthority(file) {
  const entries = Buffer.from(readFileSync(file));
  // An entry is its family, then four strings, each after its length.
  for (let at = 0; at + 2 <= entries.length; ) {
    entries.writeUInt16BE(0xffff, at);
    at += 2;
    for (let field = 0; field < 4; field += 1) {
      at += 2 + entries.readUInt16BE(at);
    }
  }
  return entries;
}

/** A temporary HOME, its XDG folders and the environment of an instance using them. */
function createSandbox(language, theme, appearance) {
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
  for (const [name, layout] of Object.entries(LAYOUTS)) {
    writeFileSync(join(config, "layouts", `${name}.toml`), layout);
  }
  mkdirSync(join(config, "profiles"), { recursive: true });
  for (const [name, colors] of Object.entries(PROFILES)) {
    writeFileSync(
      join(config, "profiles", `${name}.toml`),
      `[colors]\nbackground = "${colors[appearance]}"\n`,
    );
  }
  writeFileSync(join(config, "keybindings.toml"), '[keybindings]\n"Ctrl+Alt+F" = "assistant_fix"\n');

  const state = join(folders.XDG_STATE_HOME, "graphene");
  mkdirSync(state, { recursive: true });
  // The first steps window, which would cover the captures, is already seen.
  writeFileSync(join(state, "help.json"), JSON.stringify({ onboarding_seen: true }));
  // The settings window, as large as the terminal one.
  writeFileSync(
    join(state, "settings-window.json"),
    JSON.stringify({ ...WINDOW, maximized: false, placement: null }),
  );

  // What the instance reads instead of the accounts of the machine.
  const uid = process.getuid();
  const gid = process.getgid();
  writeFileSync(join(root, "passwd"), `demo:x:${uid}:${gid}::${home}:/bin/bash\n`);
  writeFileSync(join(root, "group"), `demo:x:${gid}:\n`);

  let authority = process.env.XAUTHORITY || join(process.env.HOME ?? "", ".Xauthority");
  if (existsSync(authority)) {
    const copy = join(root, "Xauthority");
    writeFileSync(copy, anyHostAuthority(authority), { mode: 0o600 });
    authority = copy;
  }

  const bin = join(root, "bin");
  mkdirSync(bin);
  writeFileSync(join(bin, "ssh"), FAKE_SSH);
  chmodSync(join(bin, "ssh"), 0o755);
  const remote = join(root, "remote");
  mkdirSync(join(remote, "site"), { recursive: true });
  writeFileSync(join(remote, "site", "index.html"), "<h1>Graphene</h1>\n");
  writeFileSync(join(remote, "site", "style.css"), "h1 { color: teal; }\n");
  writeFileSync(join(remote, ".bashrc"), FILES[".bashrc"]);
  writeFileSync(join(remote, ".bash_profile"), "cd ~/site\n. ~/.bashrc\n");

  // Built from scratch: nothing of the user's session must reach the instance. The
  // unusable bus address keeps it away from the desktop's notifications and tray.
  const env = {
    ...folders,
    PATH: [bin, process.env.PATH ?? ""].join(delimiter),
    // The key of the fake model: the keychain is out of reach, without a session bus.
    DEMO_KEY: "demo",
    // The tmux server of the scene, apart from the one of the user.
    TMUX_TMPDIR: folders.XDG_RUNTIME_DIR,
    DISPLAY: process.env.DISPLAY,
    XAUTHORITY: authority,
    DBUS_SESSION_BUS_ADDRESS: `unix:path=${join(root, "no-bus")}`,
    SHELL: "/bin/bash",
    USER: "demo",
    LOGNAME: "demo",
    LANG: "C.UTF-8",
    LC_ALL: "C.UTF-8",
  };
  return { root, env };
}

/** `command` run with the user `demo` on the machine `demo`, so that no image shows the
 * names of who captures them. */
function disguised({ root }, command) {
  return [
    "--unshare-user",
    "--unshare-uts",
    "--hostname",
    "demo",
    "--dev-bind",
    "/",
    "/",
    "--ro-bind",
    join(root, "passwd"),
    "/etc/passwd",
    "--ro-bind",
    join(root, "group"),
    "/etc/group",
    "--",
    ...command,
  ];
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

/** The visible windows of a sandbox. By process id: a search by class would also find
 * the windows of the user. The windows belong to children of `bwrap`, hence every process
 * of the sandbox. */
async function visibleWindows(sandbox) {
  const windows = [];
  for (const pid of processesOf(sandbox)) {
    try {
      const found = await run("xdotool", ["search", "--onlyvisible", "--pid", String(pid)]);
      windows.push(...found.split("\n").filter((id) => id.trim() !== ""));
    } catch {
      // No window for this one.
    }
  }
  return windows;
}

/** The first window of the instance `child`, once shown. */
async function firstWindow(sandbox, child) {
  const id = await waitFor("the window", async () => {
    if (child.exitCode !== null) {
      throw new Error(`graphene ended with the exit code ${child.exitCode}`);
    }
    return (await visibleWindows(sandbox))[0];
  });
  child.windowId = id;
  return id;
}

async function activateWindow(id) {
  await run("xdotool", ["windowactivate", "--sync", id]);
  await run("xdotool", ["windowraise", id]);
  await sleep(SETTLE_MS);
  const active = (await run("xdotool", ["getactivewindow"])).trim();
  if (active !== id) {
    throw new Error("the Graphene window lost the focus: do not use the desktop meanwhile");
  }
}

async function captureWindow(id, file) {
  // Raised right before: `import` would capture what covers the window.
  await activateWindow(id);
  await run("import", ["-window", id, "-strip", `png:${file}`]);
  if (!existsSync(file) || statSync(file).size === 0) {
    throw new Error("import wrote no image");
  }
}

/** Plays the scenario in the window of `child`, capturing each scene into the file
 * `target` gives for it. */
async function play(binary, sandbox, child, target, model) {
  const asked = model.requests();
  const ctl = (...args) => run(binary, ["ctl", ...args], sandbox.env);
  const windowId = await firstWindow(sandbox, child);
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
  const activate = (id = windowId) => activateWindow(id);

  // A shortcut of the window, not of the program: only the keyboard reaches it.
  const press = async (keys, id) => {
    await activate(id);
    await run("xdotool", ["key", "--clearmodifiers", keys]);
  };
  const capture = (scene, id = windowId) => captureWindow(id, target(scene));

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

  // The settings have a window of their own, which opens on the theme section, so no
  // translated text has to be found.
  await press("ctrl+comma");
  const settingsId = await waitFor("the settings window", async () =>
    (await visibleWindows(sandbox)).find((id) => id !== windowId),
  );
  await capture("settings", settingsId);
  await press("ctrl+alt+w", settingsId);
  await waitFor("the settings window to close", async () =>
    (await visibleWindows(sandbox)).includes(settingsId) ? undefined : true,
  );

  const tabs = async () => JSON.parse(await ctl("list", "--json")).windows[0]?.tabs ?? [];
  /** Opens tabs with `ctl`, closes every other one, and gives the panes of the first. */
  const replaceTabs = async (...args) => {
    const old = (await tabs()).map((tab) => tab.id);
    await ctl(...args);
    const opened = await waitFor("the new tab", async () => {
      const found = (await tabs()).filter((tab) => !old.includes(tab.id));
      return found.length > 0 ? found : undefined;
    });
    for (const id of old) {
      await ctl("close", "--tab", id);
    }
    const panes = opened[0].panes.map((pane) => pane.id);
    for (const pane of panes) {
      await shows(pane, PROMPT);
    }
    return panes;
  };
  const shows = (pane, text) =>
    waitFor(`"${text}" in the pane`, async () =>
      (await ctl("get-text", "--pane", pane)).includes(text) ? true : undefined,
    );
  const fresh = async (title) =>
    (await replaceTabs("new-tab", "--title", title, "--cwd", join(sandbox.env.HOME, PROJECT)))[0];
  /** Types with the keyboard, for what `ctl` cannot reach: the editor of the prompt. */
  const keyboard = async (text) => {
    await activate();
    await run("xdotool", ["type", "--clearmodifiers", "--delay", "30", "--", text]);
  };

  let pane = await fresh(PROJECT);
  await type(pane, SCENARIO.main[0]);
  await type(pane, SCENARIO.main[1]);
  await type(pane, SCENARIO.side[0]);
  await press("ctrl+shift+Prior");
  await press("ctrl+shift+Prior");
  await press("ctrl+shift+m");
  await press("ctrl+shift+f");
  await keyboard("forecast");
  await capture("command-blocks");
  await press("Escape");

  pane = await fresh(PROJECT);
  await type(pane, SCENARIO.main[0]);
  await keyboard("for city in oslo bergen tromso; do");
  await press("shift+Return");
  await keyboard('  curl -s "https://api.example.com/forecast/$city"');
  await press("shift+Return");
  await keyboard("done");
  await shows(pane, "done");
  await press("shift+Up");
  await capture("prompt-editor");

  const workspace = await replaceTabs("open-layout", "workspace");
  await shows(workspace[0], "fn main");
  await shows(workspace[1], "test result");
  await shows(workspace[2], "Finished");
  await capture("tabs-and-panes");

  pane = await fresh("server");
  await ctl("send-text", "--pane", pane, "./serve.sh\n");
  await shows(pane, "listening");
  await press("ctrl+shift+q");
  await capture("persistence");
  await press("Escape");

  pane = await fresh("web-01");
  await ctl("send-text", "--pane", pane, "ssh web-01\n");
  await shows(pane, `site ${PROMPT}`);
  await type(pane, "ls");
  await type(pane, "cat index.html");
  await capture("ssh");

  const deploy = await replaceTabs("open-layout", "deploy");
  for (const [index, name] of Object.keys(PROFILES).entries()) {
    await shows(deploy[index], name);
  }
  await capture("profiles-and-layouts");

  pane = await fresh("remote");
  await type(pane, "graphene ctl split --direction down");
  await type(pane, "graphene ctl list");
  await capture("remote-control");

  pane = await fresh(PROJECT);
  await ctl("send-text", "--pane", pane, "tmux -CC new-session -s work\n");
  // `ctl` does not see the panes of tmux: tmux tells what reached them.
  const tmux = (...args) => run("tmux", args, sandbox.env);
  const tmuxShows = (text) =>
    waitFor(`"${text}" in tmux`, async () =>
      (await tmux("capture-pane", "-p", "-t", "work")).includes(text) ? true : undefined,
    );
  // The tab of the session takes the focus by itself.
  const tmuxType = async (command) => {
    await tmuxShows(PROMPT);
    await sleep(SETTLE_MS);
    await tmux("send-keys", "-t", "work", command, "Enter");
  };
  await tmuxType("cat src/main.rs");
  await tmuxShows("fn main");
  await tmux("split-window", "-h", "-t", "work", "-c", join(sandbox.env.HOME, PROJECT));
  await waitFor("the split of tmux", async () =>
    (await tmux("list-panes", "-t", "work")).trim().split("\n").length === 2 ? true : undefined,
  );
  await tmuxType("./test.sh");
  await tmuxShows("test result");
  await capture("tmux");
  // `ctl` sees no tab of tmux: the session is ended, back to the pane which opened it.
  const control = pane;
  await tmux("kill-server");
  await waitFor("the end of the tmux session", async () =>
    (await ctl("get-text", "--pane", control)).split(PROMPT).length > 2 ? true : undefined,
  );

  // Last: the assistant is turned on for this scene only, its buttons stay out of the
  // other images.
  pane = await fresh(PROJECT);
  appendFileSync(
    join(sandbox.env.XDG_CONFIG_HOME, "graphene", "config.toml"),
    `\n[ai]\nenabled = true\n\n[ai.providers.ollama]\ntype = "openai"\nbase_url = "${model.url}"\nmodel = "llama3.2"\napi_key_env = "DEMO_KEY"\n`,
  );
  await type(pane, "./test.sh");
  await press("ctrl+alt+f");
  await waitFor("the question of the assistant", async () =>
    model.requests() > asked ? true : undefined,
  );
  await sleep(SETTLE_MS);
  await capture("assistant");
}

/** The names of the built-in themes, in the order of the application, which leaves the
 * hidden ones out. */
function builtInThemes() {
  const source = readFileSync(join(REPOSITORY, "src", "theme", "mod.rs"), "utf8");
  const list = source.match(/const BUILT_IN[^=]*=\s*&\[([\s\S]*?)\n\];/)?.[1] ?? "";
  const names = [...list.matchAll(/themes\/([a-z0-9-]+)\.toml/g)].map((match) => match[1]);
  if (names.length === 0) {
    throw new Error("no built-in theme found in src/theme/mod.rs");
  }
  return names;
}

/** Captures one window in every theme of `names`, changing the theme of the running
 * instance, and assembles them with their names into `file`. */
async function captureThemes(binary, sandbox, child, names, file) {
  const windowId = await firstWindow(sandbox, child);
  const ctl = (...args) => run(binary, ["ctl", ...args], sandbox.env);
  const pane = await waitFor("the pane", async () =>
    JSON.parse(await ctl("list", "--json")).windows[0]?.tabs[0]?.panes[0]?.id,
  );
  await waitFor("the shell prompt", async () =>
    (await ctl("get-text", "--pane", pane)).includes(PROMPT) ? true : undefined,
  );
  await ctl("send-text", "--pane", pane, "./colors.sh\n");
  await waitFor("the end of the colors", async () => {
    const block = JSON.parse(await ctl("get-text", "--pane", pane, "--block", "1", "--json"));
    return block.command === "./colors.sh" ? true : undefined;
  });
  const config = join(sandbox.env.XDG_CONFIG_HOME, "graphene", "config.toml");
  const tiles = [];
  // Out of the way, or the block under the pointer would show its buttons.
  const { width, height } = THEMES_WINDOW;
  await run("xdotool", ["mousemove", "--window", windowId, `${width - 4}`, `${height - 4}`]);
  for (const name of names) {
    // The window applies the change by itself.
    writeFileSync(config, configToml("en-US", name, THEMES_WINDOW));
    const tile = join(sandbox.root, `${name}.png`);
    await captureWindow(windowId, tile);
    tiles.push("-label", name, tile);
  }
  const layout = ["-pointsize", "24", "-tile", `${THEMES_COLUMNS}x`, "-geometry", "+8+8"];
  await run("montage", [...layout, ...tiles, "-depth", "8", "-strip", `png:${file}`]);
}

/** Starts an instance for the themes image and writes it to `file`. */
async function themesImage(binary, file, started) {
  const names = builtInThemes();
  const sandbox = createSandbox("en-US", names[0], "dark");
  started(sandbox);
  try {
    const config = join(sandbox.env.XDG_CONFIG_HOME, "graphene");
    writeFileSync(join(config, "config.toml"), configToml("en-US", names[0], THEMES_WINDOW));
    writeFileSync(join(config, "layouts", `${THEMES_LAYOUT}.toml`), THEMES_LAYOUT_TOML);
    const script = join(sandbox.env.HOME, PROJECT, "colors.sh");
    writeFileSync(script, COLORS);
    chmodSync(script, 0o755);
    const child = spawn("bwrap", disguised(sandbox, [binary, "--layout", THEMES_LAYOUT]), {
      cwd: sandbox.env.HOME,
      env: sandbox.env,
      stdio: ["ignore", "ignore", "inherit"],
    });
    const failed = new Promise((_, reject) => child.on("error", reject));
    const captured = captureThemes(binary, sandbox, child, names, file);
    await Promise.race([captured, failed]).catch((error) => showFailure(child.windowId, error));
  } finally {
    await destroySandbox(sandbox);
  }
}

/** A local model on the loopback address, answering `answer` to every request. */
function serveModel(answer) {
  const server = createServer((request, response) => {
    request.resume();
    request.on("end", () => {
      response.writeHead(200, { "content-type": "text/event-stream" });
      const chunk = { choices: [{ index: 0, delta: { content: answer() } }] };
      response.end(`data: ${JSON.stringify(chunk)}\n\ndata: [DONE]\n\n`);
    });
  });
  return new Promise((resolve, reject) => {
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => resolve(server));
  });
}

/** The languages of a comma separated `list`, all of them without one. */
function parseLanguages(list) {
  const known = Object.keys(LANGUAGES);
  if (list === undefined) {
    return ["en"];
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
  cpSync(join(staging, THEMES_IMAGE), join(out, THEMES_IMAGE));
  console.log(`wrote ${join(out, THEMES_IMAGE)}`);
  // Without a language (--themes-only), the captured scenes stay.
  for (const language of languages.length === 0 ? [] : Object.keys(LANGUAGES)) {
    rmSync(join(out, language), { recursive: true, force: true });
  }
  for (const language of languages) {
    cpSync(join(staging, language), join(out, language), { recursive: true });
    console.log(`wrote ${join(out, language)}`);
  }
}

/** Throws `error`, after saving what the window of the failed scene shows. */
async function showFailure(windowId, error) {
  if (windowId !== undefined) {
    const file = join(tmpdir(), "graphene-screenshots-failure.png");
    try {
      await run("import", ["-window", windowId, "-strip", `png:${file}`]);
      error.message += `; the window is in ${file}`;
    } catch {
      // The window is gone: the error alone is reported.
    }
  }
  throw error;
}

async function main() {
  const { values } = parseArgs({
    options: {
      out: { type: "string" },
      languages: { type: "string" },
      "themes-only": { type: "boolean" },
      help: { type: "boolean", short: "h" },
    },
  });
  if (values.help) {
    console.log(USAGE);
    return;
  }
  const out = values.out ? resolve(values.out) : OUTPUT;
  const languages = values["themes-only"] ? [] : parseLanguages(values.languages);
  checkRequirements();
  const binary = build();

  let answer = "";
  let requests = 0;
  const server = await serveModel(() => {
    requests += 1;
    return answer;
  });
  const model = {
    url: `http://127.0.0.1:${server.address().port}/v1`,
    requests: () => requests,
  };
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
        sandbox = createSandbox(LANGUAGES[language], theme, appearance);
        answer = ANSWERS[LANGUAGES[language]] + SUGGESTION;
        try {
          const child = spawn("bwrap", disguised(sandbox, [binary, "--layout", LAYOUT]), {
            cwd: sandbox.env.HOME,
            env: sandbox.env,
            stdio: ["ignore", "ignore", "inherit"],
          });
          const failed = new Promise((_, reject) => child.on("error", reject));
          const target = (scene) => join(staging, language, `${scene}-${appearance}.png`);
          await Promise.race([play(binary, sandbox, child, target, model), failed]).catch(
            (error) => showFailure(child.windowId, error),
          );
        } finally {
          await destroySandbox(sandbox);
        }
      }
    }
    await themesImage(binary, join(staging, THEMES_IMAGE), (started) => {
      sandbox = started;
    });
    mkdirSync(out, { recursive: true });
    install(staging, out, languages);
    const images = languages.length * Object.keys(THEMES).length * SCENES.length + 1;
    const seconds = Math.round((Date.now() - started) / 1000);
    console.log(`captured ${images} images in ${seconds} s`);
  } finally {
    rmSync(staging, { recursive: true, force: true });
    server.close();
  }
}

/** What `scripts/demo-video.mjs` reuses to run the same isolated instance. */
export {
  build,
  createSandbox,
  destroySandbox,
  disguised,
  LAYOUT,
  onPath,
  processesOf,
  PROJECT,
  PROMPT,
  run,
  SCENARIO,
  signal,
  THEMES,
  waitFor,
  WINDOW,
};

// Only when run as a program, not when imported.
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(`screenshots: ${error.message}`);
    process.exitCode = 1;
  });
}
