#!/usr/bin/env node
// Record the demo video of Graphene: the real window, one clip per feature, each with its
// title, then an MP4 with music, a silent MP4 and a GIF.
//
// Linux on X11 only. Same requirements and isolation as `screenshots.mjs`, plus `ffmpeg`
// (with `x11grab` and `libass`) and `loginctl` when there is a session to check.

import { execFileSync, spawn } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import {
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
  signal,
  THEMES,
  waitFor,
  WINDOW,
} from "./screenshots.mjs";

const REPOSITORY = resolve(fileURLToPath(import.meta.url), "../..");
const FPS = 30;
/** Scales every pause of the scenario. The tests, which record nothing, shorten them. */
const PACE = Number(process.env.GRAPHENE_DEMO_PACE || 1);
const pause = (ms) => sleep(ms * PACE);
const TYPING_DELAY_MS = 55;
/** The band under the window, where the titles go without hiding anything. */
const BAND = 90;
const FRAME = { width: WINDOW.width, height: WINDOW.height + BAND };
const BACKGROUND = "0x0d1117";
/** The icon of the application, above the title of the cards. */
const ICON = join(REPOSITORY, "packaging", "graphene.png");
const ICON_SIZE = 160;
const ICON_TOP = 170;
/** Seconds of the fade at the end, of the picture and of the music. */
const FADE_OUT = 5;
/** How long the cards stay. The first one lasts as long as the introduction of the music
 * of the demo, so the first feature starts with it. */
const INTRO_SECONDS = 6.83;
const OUTRO_SECONDS = 6;
/** The first card in `demo-x.mp4`: a post plays muted by itself, a long still title would
 * be scrolled past. */
const X_INTRO_SECONDS = 1.5;
const LANGUAGES = { en: "en-US", fr: "fr" };

const CARDS = {
  intro: {
    en: ["Graphene Term", "A terminal with command blocks, for Linux and macOS"],
    fr: ["Graphene Term", "Un terminal avec des blocs de commandes, pour Linux et macOS"],
  },
  outro: {
    en: ["graphene.marmotz.dev", "Open source, MIT or Apache-2.0"],
    fr: ["graphene.marmotz.dev", "Libre, sous licence MIT ou Apache-2.0"],
  },
};

/**
 * One clip per feature, in this order. `setup` runs off camera in a fresh tab, `play` is
 * recorded. To change the video, edit this list.
 */
const SCENES = [
  {
    id: "blocks",
    title: { en: "Every command is a block", fr: "Chaque commande est un bloc" },
    async play({ command, press }) {
      await command("ls");
      await command("./build.sh");
      await press("ctrl+shift+z");
      await pause(1200);
      await press("ctrl+shift+z");
      await command("./test.sh");
    },
  },
  {
    id: "failures",
    title: { en: "Failures explained, without AI", fr: "Les échecs expliqués, sans IA" },
    /** The explanations come with the tips, off in the rest of the demo. */
    tips: true,
    async play({ command }) {
      await command("carg build");
      await pause(2500);
    },
  },
  {
    id: "filter",
    title: { en: "Filter an output without running it again", fr: "Filtrer une sortie sans relancer la commande" },
    async setup({ command }) {
      await command("./test.sh");
    },
    async play({ press, keyboard }) {
      await press("ctrl+shift+l");
      await keyboard("sky");
      await pause(1800);
    },
  },
  {
    id: "structured",
    title: { en: "JSON, YAML and CSV as trees and tables", fr: "JSON, YAML et CSV en arbres et tableaux" },
    async play({ command, press }) {
      await command("cat forecast.json");
      await press("ctrl+shift+j");
      await pause(2000);
    },
  },
  {
    id: "search",
    title: { en: "Search the whole history", fr: "Chercher dans tout l'historique" },
    async setup({ command }) {
      await command("cat src/main.rs");
      await command("./test.sh");
    },
    async play({ press, keyboard }) {
      await press("ctrl+shift+f");
      await keyboard("forecast");
      await pause(1500);
      await press("Escape");
    },
  },
  {
    id: "palette",
    title: { en: "Every action in the command palette", fr: "Toutes les actions dans la palette" },
    async play({ press, keyboard }) {
      await press("ctrl+shift+p");
      await pause(600);
      await keyboard("split");
      await pause(1500);
      await press("Escape");
    },
  },
  {
    id: "panes",
    title: { en: "Tabs and split panes", fr: "Onglets et panneaux" },
    async play({ command, press, keyboard }) {
      await command("cat src/main.rs");
      await press("ctrl+shift+e");
      await pause(700);
      await keyboard("./test.sh\n");
      await pause(900);
      await press("ctrl+shift+o");
      await pause(700);
      await keyboard("./build.sh\n");
      await pause(1500);
      await press("ctrl+shift+t");
      await pause(1500);
    },
  },
  {
    id: "persistence",
    title: { en: "Programs survive closing the window", fr: "Les programmes survivent à la fermeture" },
    async play({ press, keyboard, shows }) {
      await keyboard("./serve.sh\n");
      await shows("listening");
      await pause(600);
      await press("ctrl+shift+q");
      await pause(2500);
      await press("Escape");
    },
  },
  {
    id: "ssh",
    title: { en: "Blocks over SSH, nothing to install", fr: "Des blocs en SSH, rien à installer" },
    async play({ command, keyboard, shows }) {
      await keyboard("ssh web-01\n");
      await shows(`site ${PROMPT}`);
      await command("ls");
      await command("cat index.html");
    },
  },
];

const USAGE = `usage: node scripts/demo-video.mjs [options]

  --out <dir>        output folder (default target/demo)
  --language <code>  ${Object.keys(LANGUAGES).join(" or ")} (default en)
  --theme <name>     ${Object.keys(THEMES).join(" or ")} (default dark)
  --scenes <list>    comma separated, among ${SCENES.map((scene) => scene.id).join(",")}
  --music <file>     music of demo.mp4; a generated one by default, "none" for no music
  --no-build         reuse the release binary already built
  --music-only       put the music of --music on the video already in <dir>, recording
                     nothing

Writes demo.mp4 (with music), demo-x.mp4 (the same with a short first card, for a post),
demo-silent.mp4, demo.gif and timeline.txt, the start of
each part, to compose a music on.
Needs an unlocked X11 session, xdotool, ffmpeg, tmux and bwrap. Do not touch the keyboard
nor the mouse while it records.`;

/** `seconds` as an ASS timestamp, `H:MM:SS.cc`. */
function assTime(seconds) {
  const centiseconds = Math.round(seconds * 100);
  const part = (value) => String(value).padStart(2, "0");
  return `${Math.floor(centiseconds / 360_000)}:${part(Math.floor(centiseconds / 6000) % 60)}:${part(
    Math.floor(centiseconds / 100) % 60,
  )}.${part(centiseconds % 100)}`;
}

/** The subtitles of a clip: a banner at the bottom, or a centered card. */
function subtitles({ title, subtitle }) {
  // Braces open override blocks in ASS, a line break ends the event.
  const clean = (text) => text.replace(/[{}\n\\]/g, " ");
  const event = (style, text) =>
    `Dialogue: 0,${assTime(0)},${assTime(3600)},${style},,0,0,0,,{\\fad(300,0)}${clean(text)}`;
  const events = subtitle
    ? [event("Card", title), event("Sub", subtitle)]
    : [event("Banner", title)];
  return `[Script Info]
ScriptType: v4.00+
PlayResX: ${FRAME.width}
PlayResY: ${FRAME.height}

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, OutlineColour, BackColour, Bold, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV
Style: Banner,sans-serif,36,&H00FFFFFF,&H00000000,&H00000000,1,1,0,0,2,40,40,24
Style: Card,sans-serif,72,&H00FFFFFF,&H00000000,&H00000000,1,1,0,0,5,40,40,0
Style: Sub,sans-serif,30,&H00C8C0B8,&H00000000,&H00000000,0,1,0,0,2,40,40,240

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
${events.join("\n")}
`;
}

/** A soft loop of four chords with an arpeggio, as a 16 bit stereo WAV: our own music, so
 * the video carries no rights of anyone. */
function music() {
  const rate = 44_100;
  const beat = 0.3;
  const chords = [
    [57, 60, 64],
    [53, 57, 60],
    [48, 52, 55],
    [55, 59, 62],
  ];
  const frequency = (note) => 440 * 2 ** ((note - 69) / 12);
  const barSamples = Math.round(rate * beat * 8);
  const samples = barSamples * chords.length;
  const data = Buffer.alloc(44 + samples * 4);
  data.write("RIFF", 0);
  data.writeUInt32LE(36 + samples * 4, 4);
  data.write("WAVEfmt ", 8);
  data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20);
  data.writeUInt16LE(2, 22);
  data.writeUInt32LE(rate, 24);
  data.writeUInt32LE(rate * 4, 28);
  data.writeUInt16LE(4, 32);
  data.writeUInt16LE(16, 34);
  data.write("data", 36);
  data.writeUInt32LE(samples * 4, 40);
  for (let index = 0; index < samples; index += 1) {
    const chord = chords[Math.floor(index / barSamples)];
    const inBar = (index % barSamples) / rate;
    const step = Math.floor(inBar / beat);
    const inStep = inBar - step * beat;
    const swell = Math.min(1, inBar / 0.4, (beat * 8 - inBar) / 0.4);
    const pad = chord.reduce((sum, note) => sum + Math.sin(2 * Math.PI * frequency(note) * inBar), 0);
    const pluck =
      Math.sin(2 * Math.PI * frequency(chord[step % 3] + 12) * inStep) *
      Math.min(1, inStep / 0.01) *
      Math.exp(-inStep * 9);
    for (const [channel, side] of [0.8, 1].entries()) {
      const value = pad * swell * 0.07 + pluck * 0.18 * (channel === 0 ? side : 1.8 - side);
      data.writeInt16LE(Math.round(value * 32_767), 44 + index * 4 + channel * 2);
    }
  }
  return data;
}

const ENCODE = ["-c:v", "libx264", "-preset", "slow", "-crf", "20", "-pix_fmt", "yuv420p"];
const ffmpeg = (folder, ...args) =>
  execFileSync("ffmpeg", ["-hide_banner", "-loglevel", "error", "-y", ...args], {
    cwd: folder,
    stdio: ["ignore", "ignore", "inherit"],
  });

/** Starts recording the window into `file`, and returns the function which ends it. */
async function record(windowId, file) {
  const child = spawn(
    "ffmpeg",
    [
      ...["-hide_banner", "-loglevel", "error", "-y", "-progress", "pipe:1"],
      ...["-f", "x11grab", "-framerate", String(FPS), "-draw_mouse", "0"],
      ...["-window_id", windowId, "-i", process.env.DISPLAY],
      ...["-c:v", "libx264", "-preset", "ultrafast", "-qp", "0", file],
    ],
    { stdio: ["pipe", "pipe", "inherit"] },
  );
  const ended = new Promise((done, failed) => {
    child.on("error", failed);
    child.on("close", done);
  });
  await Promise.race([
    new Promise((started) => child.stdout.once("data", started)),
    ended.then((code) => {
      throw new Error(`ffmpeg ended before recording, with the exit code ${code}`);
    }),
  ]);
  child.stdout.resume();
  return async () => {
    child.stdin.end("q");
    const code = await ended;
    if (code !== 0) {
      throw new Error(`ffmpeg failed to record, with the exit code ${code}`);
    }
  };
}

/** Keystrokes sent to a locked screen would reach its password field. */
async function checkUnlocked() {
  const session = process.env.XDG_SESSION_ID;
  if (!session || !onPath("loginctl")) {
    return;
  }
  const hint = await run("loginctl", ["show-session", session, "-p", "LockedHint"]);
  if (hint.trim() === "LockedHint=yes") {
    throw new Error("the screen is locked: unlock it and run again");
  }
}

/** Records the clips of `scenes` into `folder`, as `<id>.mkv`. */
async function recordScenes(binary, sandbox, child, scenes, folder) {
  const ctl = (...args) => run(binary, ["ctl", ...args], sandbox.env);
  const windowId = await waitFor("the window", async () => {
    if (child.exitCode !== null) {
      throw new Error(`graphene ended with the exit code ${child.exitCode}`);
    }
    for (const pid of processesOf(sandbox)) {
      try {
        const found = await run("xdotool", ["search", "--onlyvisible", "--pid", String(pid)]);
        const id = found.split("\n").find((line) => line.trim() !== "");
        if (id) {
          return id.trim();
        }
      } catch {
        // No window for this one.
      }
    }
    return undefined;
  });

  const tabs = async () => JSON.parse(await ctl("list", "--json")).windows[0]?.tabs ?? [];
  const activate = async () => {
    await checkUnlocked();
    await run("xdotool", ["windowactivate", "--sync", windowId]);
    const active = (await run("xdotool", ["getactivewindow"])).trim();
    if (active !== windowId) {
      throw new Error("the Graphene window lost the focus: do not use the desktop meanwhile");
    }
  };

  for (const scene of scenes) {
    // A tab of its own, so that a scene does not depend on the ones before.
    const old = (await waitFor("the tabs", async () => ((await tabs()).length ? tabs() : undefined))).map(
      (tab) => tab.id,
    );
    await ctl("new-tab", "--title", PROJECT, "--cwd", join(sandbox.env.HOME, PROJECT));
    const tab = await waitFor("the new tab", async () => (await tabs()).find((found) => !old.includes(found.id)));
    for (const id of old) {
      await ctl("close", "--tab", id);
    }
    const pane = tab.panes[0].id;
    const shows = (text) =>
      waitFor(`"${text}" in the pane`, async () =>
        (await ctl("get-text", "--pane", pane)).includes(text) ? true : undefined,
      );
    await shows(PROMPT);

    const press = async (keys) => {
      await activate();
      await run("xdotool", ["key", "--clearmodifiers", keys]);
      await pause(400);
    };
    /** Types `text` as a person would. A line break is the `Return` key: `xdotool type`
     * would send a line feed, which the terminal does not take for `Enter`. */
    const keyboard = async (text) => {
      for (const [index, line] of text.split("\n").entries()) {
        if (index > 0) {
          await press("Return");
        }
        if (line !== "") {
          await activate();
          const delay = String(Math.round(TYPING_DELAY_MS * PACE));
          await run("xdotool", ["type", "--clearmodifiers", "--delay", delay, "--", line]);
        }
      }
    };
    const command = async (text) => {
      await keyboard(`${text}\n`);
      await waitFor(`the end of ${text}`, async () => {
        const block = JSON.parse(await ctl("get-text", "--pane", pane, "--block", "1", "--json"));
        return block.command === text ? true : undefined;
      });
      await pause(900);
    };
    const tools = { command, keyboard, press, shows };

    // Reloaded live by the window.
    const config = join(sandbox.env.XDG_CONFIG_HOME, "graphene", "config.toml");
    writeFileSync(config, readFileSync(config, "utf8").replace(/^tips = .*$/m, `tips = ${scene.tips === true}`));
    await scene.setup?.(tools);
    await activate();
    await pause(800);
    const stop = await record(windowId, join(folder, `${scene.id}.mkv`));
    try {
      await pause(600);
      await scene.play(tools);
      await pause(800);
    } finally {
      await stop();
    }
    console.log(`recorded ${scene.id}`);
  }
}

const duration = (folder, file) =>
  Number(
    execFileSync("ffprobe", ["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", file], {
      cwd: folder,
      encoding: "utf8",
    }),
  );

/** `m:ss.s` of `seconds`. */
const clock = (seconds) => {
  const tenths = Math.round(seconds * 10);
  return `${Math.floor(tenths / 600)}:${((tenths % 600) / 10).toFixed(1).padStart(4, "0")}`;
};

/** Writes `demo.mp4` in `folder`: `video` with `musicFile`, or with the generated music,
 * looped if shorter and faded out at the end. */
function addMusic(folder, video, musicFile) {
  let source = musicFile && resolve(musicFile);
  if (!source) {
    source = join(folder, "music.wav");
    writeFileSync(source, music());
  }
  const length = duration(folder, video);
  ffmpeg(
    folder,
    ...["-i", video, "-stream_loop", "-1", "-i", source],
    ...["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-c:a", "aac", "-b:a", "192k"],
    ...["-af", `afade=t=out:st=${Math.max(0, length - FADE_OUT)}:d=${FADE_OUT}`],
    ...["-t", String(length), "-movflags", "+faststart", "demo.mp4"],
  );
  // Cut from the start of the card, picture and music together, so both stay in step.
  ffmpeg(
    folder,
    ...["-ss", String((INTRO_SECONDS - X_INTRO_SECONDS).toFixed(2)), "-i", "demo.mp4"],
    ...[...ENCODE, "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "demo-x.mp4"],
  );
}

/** Titles the clips, joins them between two cards, and writes the outputs. */
function assemble(folder, out, scenes, language, musicFile) {
  const part = (name, card, input, filter = "", after = "") => {
    writeFileSync(join(folder, `${name}.ass`), subtitles(card));
    // Relative names, with `folder` as the current directory: no filter escaping.
    const titled = `${filter}ass=${name}.ass,fps=${FPS}`;
    // A card has a subtitle, and the icon above its title.
    const graph = card.subtitle
      ? [
          "-i",
          ICON,
          "-filter_complex",
          `[1:v]scale=${ICON_SIZE}:${ICON_SIZE}[icon];[0:v]${titled}[text];[text][icon]overlay=(W-w)/2:${ICON_TOP}${after}`,
        ]
      : ["-vf", `${titled}${after}`];
    ffmpeg(folder, ...input, ...graph, ...ENCODE, "-an", `${name}.mp4`);
    return `file '${name}.mp4'\n`;
  };
  const card = (name, seconds, after) => {
    const [title, subtitle] = CARDS[name][language];
    const source = `color=c=${BACKGROUND}:s=${FRAME.width}x${FRAME.height}:d=${seconds}:r=${FPS}`;
    return part(name, { title, subtitle }, ["-f", "lavfi", "-i", source], "", after);
  };
  const list = [
    card("intro", INTRO_SECONDS),
    ...scenes.map((scene) =>
      part(
        scene.id,
        { title: scene.title[language] },
        ["-i", `${scene.id}.mkv`],
        `pad=${FRAME.width}:${FRAME.height}:0:0:${BACKGROUND},`,
      ),
    ),
    // The picture fades out with the music.
    card("outro", OUTRO_SECONDS, `,fade=t=out:st=${OUTRO_SECONDS - FADE_OUT}:d=${FADE_OUT}`),
  ];
  writeFileSync(join(folder, "parts.txt"), list.join(""));
  ffmpeg(folder, "-f", "concat", "-i", "parts.txt", "-c", "copy", "-movflags", "+faststart", "demo-silent.mp4");

  let start = 0;
  const timeline = ["intro", ...scenes.map((scene) => scene.id), "outro"].map((name) => {
    const line = `${clock(start)}  ${name}`;
    start += duration(folder, `${name}.mp4`);
    return line;
  });
  writeFileSync(join(folder, "timeline.txt"), `${timeline.join("\n")}\n${clock(start)}  end\n`);

  const outputs = ["demo-silent.mp4", "demo.gif", "timeline.txt"];
  if (musicFile !== "none") {
    addMusic(folder, "demo-silent.mp4", musicFile);
    outputs.unshift("demo.mp4", "demo-x.mp4");
  }
  ffmpeg(
    folder,
    ...["-i", "demo-silent.mp4", "-vf"],
    "fps=12,scale=800:-1:flags=lanczos,split[a][b];[a]palettegen=stats_mode=diff[p];[b][p]paletteuse=dither=none",
    "demo.gif",
  );

  mkdirSync(out, { recursive: true });
  // No output of a previous run stays next to the new ones.
  for (const name of ["demo.mp4", "demo-x.mp4"]) {
    rmSync(join(out, name), { force: true });
  }
  for (const name of outputs) {
    copyFileSync(join(folder, name), join(out, name));
    console.log(`wrote ${join(out, name)}`);
  }
}

function parseOptions(args) {
  const { values } = parseArgs({
    args,
    options: {
      out: { type: "string" },
      language: { type: "string", default: "en" },
      theme: { type: "string", default: "dark" },
      scenes: { type: "string" },
      music: { type: "string" },
      "no-build": { type: "boolean" },
      "music-only": { type: "boolean" },
      help: { type: "boolean", short: "h" },
    },
  });
  if (!Object.hasOwn(LANGUAGES, values.language)) {
    throw new Error(`unknown language "${values.language}": expected ${Object.keys(LANGUAGES).join(", ")}`);
  }
  if (!Object.hasOwn(THEMES, values.theme)) {
    throw new Error(`unknown theme "${values.theme}": expected ${Object.keys(THEMES).join(", ")}`);
  }
  const known = SCENES.map((scene) => scene.id);
  const wanted = values.scenes?.split(",").map((name) => name.trim()) ?? known;
  const unknown = wanted.find((name) => !known.includes(name));
  if (unknown !== undefined) {
    throw new Error(`unknown scene "${unknown}": expected ${known.join(", ")}`);
  }
  return { ...values, scenes: SCENES.filter((scene) => wanted.includes(scene.id)) };
}

async function main() {
  const options = parseOptions(process.argv.slice(2));
  if (options.help) {
    console.log(USAGE);
    return;
  }
  const target = resolve(REPOSITORY, process.env.CARGO_TARGET_DIR || "target");
  const out = resolve(options.out ?? join(target, "demo"));
  if (options.music && options.music !== "none" && !existsSync(options.music)) {
    throw new Error(`music not found: ${options.music}`);
  }
  if (options["music-only"]) {
    const video = join(out, "demo-silent.mp4");
    if (!existsSync(video) || options.music === "none") {
      throw new Error(`--music-only needs a music and ${video}: record the video first`);
    }
    const folder = mkdtempSync(join(tmpdir(), "graphene-demo-"));
    try {
      addMusic(folder, video, options.music);
      for (const name of ["demo.mp4", "demo-x.mp4"]) {
        copyFileSync(join(folder, name), join(out, name));
        console.log(`wrote ${join(out, name)}`);
      }
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
    return;
  }
  if (process.platform !== "linux" || !process.env.DISPLAY) {
    throw new Error("the demo is recorded on Linux from an X11 session");
  }
  for (const program of ["xdotool", "ffmpeg", "tmux", "bwrap"]) {
    if (!onPath(program)) {
      throw new Error(`${program} not found`);
    }
  }
  await checkUnlocked();
  const binary = options["no-build"] ? join(target, "release", "graphene") : build();

  const folder = mkdtempSync(join(tmpdir(), "graphene-demo-"));
  const sandbox = createSandbox(LANGUAGES[options.language], THEMES[options.theme], options.theme);
  const interrupt = () => {
    signal(processesOf(sandbox), "SIGKILL");
    rmSync(sandbox.root, { recursive: true, force: true });
    rmSync(folder, { recursive: true, force: true });
    process.exit(130);
  };
  process.on("SIGINT", interrupt);
  process.on("SIGTERM", interrupt);
  try {
    try {
      const child = spawn("bwrap", disguised(sandbox, [binary, "--layout", LAYOUT]), {
        cwd: sandbox.env.HOME,
        env: sandbox.env,
        stdio: ["ignore", "ignore", "inherit"],
      });
      const failed = new Promise((_, reject) => child.on("error", reject));
      await Promise.race([recordScenes(binary, sandbox, child, options.scenes, folder), failed]);
    } finally {
      await destroySandbox(sandbox);
    }
    assemble(folder, out, options.scenes, options.language, options.music);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

main().catch((error) => {
  console.error(`demo-video: ${error.message}`);
  process.exitCode = 1;
});
