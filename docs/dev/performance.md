# Startup and memory profile

Where the startup time and the memory of Graphene go, measured on Linux. It is the basis
of the work reducing both. The figures hold for the machine below only; the reference
results followed from release to release are in
[benchmarks/0.10.0.json](benchmarks/0.10.0.json).

## Method

### Machine and versions

| Item       | Value                                                       |
|------------|-------------------------------------------------------------|
| CPU        | AMD Ryzen 5 5600G                                            |
| GPU        | NVIDIA GeForce RTX 4070 Ti, driver 620.85.02 (Vulkan)        |
| Kernel     | 7.4.0-6-cachyos                                              |
| Session    | X11, 5120x1440, screen unlocked and machine quiet            |
| Graphene   | 0.10.0-dev, `develop` at `5c6d22e4` plus benchmark changes   |
| Toolchain  | rustc 1.99.1                                                 |
| Tools      | heaptrack 1.5.0, perf 7.4-1, Python 3.14.10                  |

Grid of every window: 100x30. The programs run in the multiplexing server, so memory is
the window plus the server (PSS).

### Isolated configuration and state

A dev build has its own runtime folder but shares the configuration and the state of an
installed Graphene. Every measurement below used empty folders, so that the user's
settings (font, effects, assistant, maximized window) change nothing:

```bash
bench=$(mktemp -d)
mkdir -p "$bench/config/graphene" "$bench/state/graphene"
printf '[updates]\ncheck = false\n' > "$bench/config/graphene/config.toml"
printf '{"welcome_seen": true, "onboarding_seen": true}\n' > "$bench/state/graphene/help.json"
XDG_CONFIG_HOME="$bench/config" XDG_STATE_HOME="$bench/state" \
    scripts/benchmark-terminals.py run --terminals graphene --out docs/dev/benchmarks/<version>.json
```

- The update check is off: no network call during a run.
- The first steps window opens once, at the first launch of a new state folder, over the
  terminal. Without `onboarding_seen` above, it would be part of the first run. It was not
  measured.
- Run the release measurement the same way, else it does not compare with the reference.

### Profiles

Release build with debug information, made without touching `Cargo.toml`:

```bash
CARGO_PROFILE_RELEASE_DEBUG=true CARGO_PROFILE_RELEASE_STRIP=none \
    CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_INCREMENTAL=false CARGO_TARGET_DIR=target/profiling cargo build --release
```

Without `CARGO_PROFILE_RELEASE_STRIP=none`, the [release profile](#release-profile) strips
the debug information asked for.

- Resident memory: `/proc/<pid>/smaps` of the window and of the server, grouped by file,
  4 s after the launch (idle) and after a `cat` of `shakespeare.txt` (11 MB, load).
- Heap: `heaptrack` on the window and on a server started by hand under heaptrack, idle
  then with the same `cat`. Pass `--record-only`, else it opens its viewer at the end.
  The symbols are demangled with `c++filt`.
- CPU: `perf record -e cycles:u -F 999 --call-graph=dwarf,16384 --user-callchains`, with
  `kernel.perf_event_paranoid=2`: user space only. Ten `cat` of the file for the load.
- Startup steps: the `graphene::perf` marks, read by the benchmark script.

## Reference figures

Median of 5 runs, with the lowest and highest one where they spread.

| Metric                            | Value |
|-----------------------------------|-------|
| Memory idle (MiB)                 | 154.7 |
| Idle: window / server (MiB)       | 148.2 / 6.6 |
| Memory under load (MiB)           | 190.2 |
| Under load: window / server (MiB) | 166.5 / 23.6 |
| Startup, `graphene -e true` (ms)  | 378 (375 to 390) |
| First frame after PTY output (ms) | 219 (203 to 243) |
| Throughput, `cat` (s)             | 0.15 |
| DOOM-fire (fps)                   | 4108 (4092 to 4151) |

The memory figures repeat within 0.5 MiB at rest (2 MiB under load), and a second series
of 5 runs gave the same medians within 5 ms for the first frame. A first series, started
while the load of builds was still decaying, gave 493 ms and 270 ms: measure on a quiet
machine.

## Targets

On the machine above, with an empty configuration. The memory at rest comes first.

| Metric                           | Reference | Target |
|----------------------------------|-----------|--------|
| Memory idle (MiB)                | 154.7     | ≤ 100  |
| Memory under load (MiB)          | 190.2     | ≤ 130  |
| First frame after PTY output (ms)| 219       | ≤ 220  |
| DOOM-fire (fps)                  | 4108      | ≥ 3700 |

## Memory

### Resident memory of the window

PSS in MiB, from `smaps` (profiling build):

| Mapping                                  | Idle  | Under load |
|------------------------------------------|-------|------------|
| `/dev/nvidiactl` (GPU driver memory)     | 77.9  | 77.9       |
| NVIDIA libraries and Vulkan loader       | 28.3  | 28.3       |
| `graphene` binary                        | 20.4  | 20.7       |
| Heap (`[heap]`)                          | 11.1  | 11.7       |
| Anonymous mappings                       | 8.5   | 31.8       |
| Other (fonts, system libraries, stack)   | 1.2   | 1.2        |
| Total                                    | 147.4 | 171.6      |

The GPU driver takes about 106 of the 147 MiB at rest (`nvidiactl` and its libraries).
Under load only the anonymous mappings grow, by 23 MiB: the scrollback.

### Heap of the window

Peak of the allocations seen by heaptrack, which does not see the memory the driver maps
itself:

| Owner                                              | Idle (MiB) | Under load (MiB) |
|----------------------------------------------------|------------|------------------|
| Scrollback grid (`alacritty_terminal` rows)        | 0.1        | 23.5             |
| Vulkan calls (driver, through `wgpu` and `ash`)    | 9.3        | 9.8              |
| Fluent bundles of the 7 languages (`src/i18n.rs`)  | 3.7        | 3.7              |
| VTE synchronized update buffer (one per pane)      | 2.0        | 2.0              |
| egui (font atlas included)                         | 1.9        | 1.5              |
| Font database and faces                            | 1.8        | 1.8              |
| Libraries without symbols                          | 1.1        | 1.1              |
| Rest (PTY reader, renderer, `wgpu`, others)        | 0.9        | 1.3              |
| Total                                              | 20.8       | 44.7             |

The scrollback is 10 000 lines of 100 cells of 24 bytes, 22.9 MiB, per pane, once full.
Compressing it is left to the compressed
scrollback work.

### Server

About 6 MiB at rest, almost all the binary (5.8 MiB, shared with the window) and 0.2 MiB
of heap. Under load, the heap peaks at 18.8 MiB:

| Owner                                               | MiB  |
|-----------------------------------------------------|------|
| Journal of the pane (`src/mux/journal.rs`)          | 12.4 |
| Output queued for the window (`Client::send`)       | 6.2  |

- The journal keeps the raw output of the pane, up to 64 MiB (`JOURNAL_CAP`) without
  shell integration. It grows with the output until that cap: a pane that printed
  hundreds of megabytes costs 64 MiB in the server.
- The queue of a client is limited to 4 MiB (`CLIENT_BACKLOG`, the pane is not read
  beyond), but it is a `VecDeque` that keeps its capacity once drained.

## Startup

Median of 5 runs, ms since the start of `main`. The GPU setup runs on its own thread,
beside the server connection, the glyphs and the shell.

| Step                                   | Time  |
|----------------------------------------|-------|
| window created                         | 10.3  |
| multiplexing server connected          | 25.1  |
| GPU instance and surface created       | 45.8  |
| GPU adapter ready                      | 53.8  |
| glyphs ready                           | 66.2  |
| shell spawned                          | 67.2  |
| GPU device ready                       | 116.1 |
| renderer ready                         | 131.9 |
| window shown                           | 175.4 |
| first PTY output                       | 195.8 |
| first frame drawn after PTY output     | 219.1 |

- The critical path is the GPU: the shell is spawned at 67 ms, the device is ready at
  116 ms. Connecting to the server (15 ms here) and loading the glyphs are not on it.
- 44 ms separate "renderer ready" from "window shown", and 20 ms "window shown" from the
  first PTY output. The marks do not break these intervals down.

CPU samples of a whole startup (user space, both processes), by library: NVIDIA
`libnvidia-glcore` 28 %, `graphene` 21 %, unresolved 19 %, `libc` 15 %, dynamic loader
5 %, NVIDIA `libnvidia-gpucomp` 5 %, `libxkbcommon` 2 %. In `graphene`, the largest leaf
functions are the hinting of glyphs (`skrifa`), the font discovery (`fontconfig_parser`,
`fontdb`) and the parsing of the configuration.

Under load, 75 % of the samples are in the thread reading the server in the window: the
terminal emulation (`Term::input` 32 %, `Row::reset` 22 %). The other threads named
`graphene` spend 7 % of all the samples in a contended mutex.

## Reduction tracks

The hypotheses drawn from the code before measuring, checked against the profile.

| Track | Verdict | Evidence |
|---|---|---|
| `MemoryHints::MemoryUsage` on the GPU device | Applied, the largest gain | [Memory hints](#memory-hints): 56 MiB less at rest, no measured loss of frames per second |
| Parse a language on demand | Applied, small | [Fluent bundles](#fluent-bundles): 3.7 MiB of heap in the profile, 7 languages parsed at once |
| ICU formatters on demand | Ruled out for memory | No ICU allocation seen by heaptrack in these runs (the formatters are only built to show a date or a number) |
| Load only the useful GPU backend | Ruled out on X11 | Vulkan alone is initialised: an opaque surface is enough there, and no GL or EGL library is mapped but those of the Vulkan driver. Not checked on Wayland |
| Reuse the font database | Ruled out | egui gets a copy of the database (`Glyphs::font_system`), without a second scan. Fonts take 1.8 MiB of heap in all |
| Buffers of the server under load | Confirmed; queue released | Journal 12.4 MiB, queue of the window 6.2 MiB kept after it is drained, now [released](#output-queue-of-the-server) |
| Buffers of the window under load | Scrollback only | 23.5 MiB of grid for 10 000 lines, the only heap that grows: it belongs to the compressed scrollback work |
| VTE synchronized update buffer (not expected) | Found by the profile, [kept](#synchronized-update-buffer) | 2.0 MiB of heap per pane, allocated by `OutputReader::new`, resident only once written |
| Release profile (LTO, one codegen unit, `strip`) | Applied: size, a little memory | [Release profile](#release-profile) |
| Server launch at startup | Ruled out | Off the critical path: connected at 25 ms, the GPU is ready at 116 ms |
| System font scan at startup | Ruled out | Off the critical path: glyphs ready at 66 ms |
| GPU initialisation | Confirmed as the critical path, no fix identified | 106 ms from "window created" to "GPU device ready", in the driver |

### Trial: release profile

`lto = "fat"`, `codegen-units = 1` and `strip = "symbols"`, set by environment variables,
not committed:

| Metric | Reference | Trial |
|---|---|---|
| Binary (MB) | 52.2 | 34.1 |
| `.text` and read-only data, `size` text (MB) | 38.5 | 33.1 |
| Memory idle (MiB) | 154.7 | 150.2 |
| Memory under load (MiB) | 190.2 | 186.1 |
| First frame after PTY output (ms) | 219 | 218 |

The trial took about 6 minutes to build from an empty target folder; the reference build
was not timed the same way.

Stripping alone takes the binary from 52.2 to 40.0 MB. Symbols are not mapped, so it only
shrinks the packages, which ship unstripped today (`--no-strip` in `scripts/package.sh`,
`!strip` in the AUR package), and makes the backtraces unreadable.

## Reductions applied

Each one is measured before and after on the machine above, with the same
[isolated configuration](#isolated-configuration-and-state), medians of 5 runs. The
baseline is the build just before the change, so it does not match the
[reference figures](#reference-figures): Graphene gained features in between.

### Memory hints

The GPU device is requested with `wgpu::MemoryHints::MemoryUsage` instead of the default
`Performance` (`device_descriptor` in `src/renderer/mod.rs`, also used by the headless
renderer of the benchmarks). rustc 1.99.1, driver 620.85.02.

| Metric | Before | After |
|---|---|---|
| Memory idle (MiB) | 162.5 | 106.2 |
| Idle: window / server (MiB) | 155.2 / 7.3 | 99.0 / 7.2 |
| Memory under load (MiB) | 196.4 | 140.3 |
| Under load: window / server (MiB) | 173.6 / 22.9 | 117.4 / 23.0 |
| DOOM-fire (fps) | 3902 | 3934 |
| Throughput, `cat` (s) | 0.15 | 0.16 |
| Startup, `graphene -e true` (ms) | 379 | 379 |
| First frame after PTY output (ms) | 217 | 203 |

Idle memory is still above the [target](#targets) of 100 MiB by 6 MiB (the window alone
is under it).

`cargo bench -- '^(gpu_prepare|present)'` against a baseline of the build before:

- `gpu_prepare` (10 cases): no change beyond the noise (within 1.5 %).
- `present/x11`, `x11_async` and `x11_pack`, the X11 presentation: no change detected.
- `present/direct`, a frame drawn and waited for: 224 us before, 240 to 258 us over three
  runs after (3 to 10 % slower, about 20 to 30 us per frame).

The first trial, on an older build, had lost 7 % of the DOOM-fire frames per second
(4108 to 3825 fps). This run does not reproduce it; the floor of 3700 fps holds in both.
Measured on this GPU and driver only.

### Fluent bundles

Each language is parsed the first time a text is looked up in it (`Bundles` in
`src/i18n.rs`), instead of the seven together. A French or English interface parses one
bundle, a regional variant (`en-GB`, `fr-CA`) its own and, for the messages it lacks, that
of its parent.

Heap taken by the bundles, read with `mallinfo2` around each parse in a temporary test (a
dev build, glibc allocator, rustc 1.99.1):

| Bundles parsed | Heap (MiB) |
|---|---|
| Before: the 7 languages | 4.38 |
| After: `fr` | 0.87 |
| After: `fr` and `fr-CA` | 0.88 |

That is about 3.5 MiB less in the window. The effect on the PSS of the whole window, on the
first frame and on the DOOM-fire frames per second was not measured separately: the session
was locked. See [all reductions together](#all-reductions-together).

### Output queue of the server

The queue of a window (`Client` in `src/mux/server/mod.rs`) is released once drained when
its capacity is over 256 KiB (`CLIENT_QUEUE_KEPT`). A smaller one is kept, not to allocate
again at each echo of a key.

The session was locked, so no window was opened and the benchmark script was not run. A
temporary script spoke the protocol to a release build of the server alone, with a runtime
folder of its own and the isolated configuration: it spawns a `cat` of `shakespeare.txt`,
reads nothing for 2 s so that the queue fills, then reads everything. PSS of the server
after that, medians of 5 runs, rustc 1.99.1:

| Metric | Before | After |
|---|---|---|
| Server at rest (MiB) | 9.5 | 9.5 |
| Server, queue full (MiB) | 18.0 | 18.1 |
| Server, queue drained (MiB) | 25.7 (25.6 to 25.9) | 21.3 (21.1 to 21.4) |
| `cat` of the file ten times, read as it comes (s) | 1.30 | 1.30 |

That is about 4.4 MiB less in the server after a burst of output. The last row is the time
until this client, a slower reader than a window, received all the output: it shows no
cost in the server, but it is not the `cat` throughput of the benchmark, which was not
measured.

### Synchronized update buffer

Not reduced: `vte` 0.15.0, the latest release, gives no way to. The buffer of synchronized
updates (`CSI ? 2026 h`) of `ansi::Processor` is created with
`Vec::with_capacity(SYNC_BUFFER_SIZE)`, a private constant of 2 MiB. No parameter, feature
or method changes it: the `Timeout` type given to the processor only drives the delay. The
development branch of `vte` had the same code when this was checked. A smaller buffer
needs a change in `vte` itself; Graphene neither forks nor vendors it for this.

It costs much less than the 2.0 MiB per pane seen by heaptrack, which counts allocations:
the pages of the reservation are only resident once written. A temporary program created
processors and gave each one synchronized update, then read its private memory
(`/proc/self/smaps_rollup`), with `vte` 0.15.0, rustc 1.99.1 and the glibc allocator:

| Private memory added (KiB)          | 1 pane | 8 panes | 32 panes |
|-------------------------------------|--------|---------|----------|
| Processors created                  | 4      | 36      | 140      |
| After an update of 64 KiB in each   | 68     | 612     | 2192     |
| After an update of 1 MiB in each    | 1028   | 8228    | 32912    |
| After an update of 2040 KiB in each | 2044   | 16356   | 65424    |

A pane costs a few KiB until its program uses synchronized updates, then about the size of
its largest one, up to 2 MiB, kept until the pane closes. The window itself was not
measured with several panes.

### Release profile

The published binaries are built with full LTO and one codegen unit, which
`release.yml` and `scripts/benchmark-terminals.py` set by environment variables:

```bash
CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1 \
    CARGO_PROFILE_RELEASE_INCREMENTAL=false cargo build --release --locked
```

`[profile.release]` in `Cargo.toml` sets none of the two, and compiles incrementally: a
local build is rebuilt in seconds after a change. Measured with
`cargo build --release --locked`, crates already downloaded, on 12 threads, rustc 1.99.1,
with a function added to the library for the rebuild:

| Profile | From an empty target folder (s) | After a change (s) | Binary (MB) |
|---|---|---|---|
| Full LTO, one codegen unit (published) | 428 | 282 | 48.1 |
| Neither | 228 | 48 | 63.3 |
| Neither, incremental (`Cargo.toml`) | 225 | 15 | 64.1 |

`[profile.bench]` sets full LTO and one codegen unit, so that `cargo bench` measures the
program as published.

What full LTO and one codegen unit changed when they were applied, with one build from an
empty target folder each:

| Metric | Before | After |
|---|---|---|
| Build time from an empty target folder (s) | 205 | 402 |
| Binary (MB) | 61.8 | 48.1 |
| `size` total: code, data and bss (MB) | 48.5 | 42.4 |
| `.tar.gz` package (MB) | 21.3 | 19.3 |
| `.deb` package (MB) | 14.9 | 13.9 |
| `.rpm` package (MB) | 16.1 | 14.9 |
| Server at rest (MiB) | 9.5 | 8.0 |
| Server, queue full (MiB) | 18.1 | 16.5 |
| Server, queue drained (MiB) | 21.3 | 19.6 |
| `cat` of the file ten times, read as it comes (s) | 1.30 | 1.30 |

The server rows are medians of 5 runs (7 for the last one), measured as for the
[output queue](#output-queue-of-the-server), without a window.

The session was locked, so no window was opened: the memory of the window, idle and under
load, the startup, the first frame, `cat` and the DOOM-fire frames per second were not
measured with this profile. The [trial](#trial-release-profile), on an older build, gave
4.5 MiB less at rest and an unchanged first frame. See
[all reductions together](#all-reductions-together).

`strip = "debuginfo"` keeps the function names, so that a backtrace stays readable;
`strip = "symbols"` would make the published binary 5.8 MB smaller. Cargo already leaves
debug information out of a release build by default, so the gain comes from `lto` and
`codegen-units`.

The packages strip nothing on top: the binary of the tarball, the `.deb` and the `.rpm` is
byte for byte the one built by `cargo build` (`--no-strip` in `scripts/package.sh`,
`!strip` in the AUR package). The AppImage copies the same file into its folder;
`appimagetool` itself was not run. The macOS package was not built.

### All reductions together

The build with every reduction above, measured with the benchmark script once the session
was unlocked, medians of 5 runs, one campaign. "Before" is the build just before the
[memory hints](#memory-hints).

| Metric | Before | After the memory hints | All | Target |
|---|---|---|---|---|
| Memory idle (MiB) | 162.5 | 106.2 | 98.9 | ≤ 100 |
| Idle: window / server (MiB) | 155.2 / 7.3 | 99.0 / 7.2 | 92.8 / 6.1 | |
| Memory under load (MiB) | 196.4 | 140.3 | 133.6 | ≤ 130 |
| Under load: window / server (MiB) | 173.6 / 22.9 | 117.4 / 23.0 | 110.6 / 23.2 | |
| First frame after PTY output (ms) | 217 | 203 | 212 | ≤ 220 |
| DOOM-fire (fps) | 3902 | 3934 | 4225 | ≥ 3700 |
| Throughput, `cat` (s) | 0.15 | 0.16 | 0.15 | |
| Startup, `graphene -e true` (ms) | 379 | 379 | 381 | |

Three targets are met. The memory under load is still 3.6 MiB above its own.

## Not measured

- Other GPUs and drivers (Mesa, the integrated GPU of the same CPU), Wayland and macOS:
  the memory of the driver, the largest part, is specific to the NVIDIA driver here.
- Kernel time: `perf_event_paranoid=2` leaves only user space, and nothing tells how long
  the startup waits for the driver or the X server.
- Several panes or windows, images, a full journal (64 MiB), long sessions.
- The first steps window and the update check.
