[Français](../fr/profiles-and-layouts.md) · [Español](../es/profiles-and-layouts.md) · [Deutsch](../de/profiles-and-layouts.md) · [Italiano](../it/profiles-and-layouts.md)

# Profiles and layouts

A **profile** is a named set of settings for a pane: the program it starts, its
directory and its environment.

- [Profile files](#profile-files)
- [Keys of a profile](#keys-of-a-profile)
- [Default profile](#default-profile)
- [Saved sessions](#saved-sessions)

## Profile files

Each profile is one file of the `profiles` folder, next to `config.toml`
(`~/.config/graphene/profiles/` on Linux). Its name is the name of the file without
`.toml`. Every key is optional:

```toml
# profiles/prod.toml
command = ["ssh", "prod"]
cwd = "~/work/api"
theme = "gruvbox-dark"

[env]
AWS_PROFILE = "prod"

[font]
family = "JetBrains Mono"
size = 14

[colors]
background = "#3b0000"
```

## Keys of a profile

| Key | What it does |
|-----|--------------|
| `command` | Program run instead of your shell, then its arguments. Without it, your shell starts with its integration. |
| `cwd` | Starting directory, `~` for your home folder. Without it, the directory of the active pane. A directory that no longer exists gives its nearest parent. |
| `[env]` | Variables added to the environment of the program. |
| `theme` | Name of a theme. Checked, not applied yet. |
| `[font]` | `family`, and `size`: points from 6 to 72, or `"+2"` / `"-1"` relative to `font.size`. Checked, not applied yet. |
| `[colors]`, `[ui]` | Colors replacing those of the theme, with the keys of a [theme file](themes.md). Checked, not applied yet. |

A file is read key by key: a mistake is described in the banner at the top of the
window, with the file, the line and the key, and the rest of the profile applies.
Saving a profile reads it again: it applies to the panes opened afterwards.

## Default profile

`profiles.default` names the profile of the panes opened without one: the first pane,
new tabs and splits. Pick it in the **Profiles** section of the
[settings tab](configuration.md#settings-tab), or in `config.toml`:

```toml
[profiles]
default = "work"
```

With `graphene -e <program>`, the program runs in the first pane instead of the
command of the profile, in the directory you launched it from; the variables of the
profile still apply.

## Saved sessions

A pane remembers its profile: [session restore](configuration.md#window) starts its
command and variables again, in the directory the pane was in. A window taken back
with its programs keeps them as they are.
