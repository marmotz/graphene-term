# English (United Kingdom). Only the messages whose text differs from en-US.ftl: every
# other message falls back to en-US.

## Settings window

# This message overrides the whole selector: keep branches that match en-US so every
# settings group keeps its own label.
settings-group = { $group ->
    [built-in-triggers] Built-in triggers
    [own-triggers] Your triggers
    [layout-list] Layouts
    [profile-list] Profiles
    [open-rules] Open rules
    [hint-patterns] Custom patterns
    [secret-rules] Detection rules
    [rules] Rules
    [startup] Startup
    [appearance] Appearance
    [effects] Effects
    [closing] Closing
    [remote-control] Remote control
    [clipboard] Clipboard
    [triggers] Triggers
    [limits] Limits
    [display] Display
    [hosts] Hosts
    [history-state] State
    [font-faces] Bold and italic
    [font-fallback] Fallback fonts
    [history-hosts] Recorded SSH hosts
    [history-commands] Excluded commands
    [history-directories] Excluded folders
   *[behavior] Behaviour
    [providers] Providers
    [failed-blocks] Failed blocks
}

## Theme editor

theme-editor-intro = Change the colours of your own themes. Built-in themes cannot be changed: duplicate one to get a copy you can edit.
theme-colors-hint = Click a swatch to pick a colour, or type or paste its #rrggbb code. Each change is saved to the theme file right away.
invalid-hex-color = Enter a colour as #rrggbb
theme-import-intro = Use a theme file of iTerm2, Kitty, Alacritty or Ghostty. Its colours are shown in the theme editor below, and nothing is written until you save.
theme-import-preview = Not saved yet: the terminal shows the colours of this imported theme until you save or cancel.
theme-import-colors-hint = Click a swatch to pick a colour, or type or paste its #rrggbb code. Nothing is written until you save.
theme-import-no-colors = This file has no background or text colour: it is not a theme Graphene can import.
theme-import-unsupported-color = { $key }: the colour { $value } is not supported and was left out.
keep-text-color = Keep the text colour
theme-color-group = { $group ->
    [terminal] Terminal colours
    [normal] Normal ANSI colours
    [bright] Bright ANSI colours
   *[interface] Interface colours
}

## Configuration errors

config-invalid-value = invalid value for `{ $path }`: { $reason ->
    [not-a-number] not a number
    [not-negative] must be a non-negative number
    [at-least] must be at least { $min }
    [greater-than-zero] must be greater than 0
    [not-empty] must not be empty
    [not-string] must be a string
    [direction] expected "right" or "down"
    [ratio] expected a number between 0 and 1
    [tab-tables] expected [[tab]] tables
    [group-tables] expected [[group]] tables
    [duplicate-group] another group already has this name
    [unknown-group] no [[group]] is named "{ $name }"
    [invalid-feature] invalid feature "{ $item }", expected "tag", "+tag", "-tag" or "tag=N" with a tag of 4 ASCII characters
    [font-style] unknown style "{ $style }", expected a weight such as "Regular" or "Bold", followed or not by "Italic" or "Oblique"
    [empty-screen] must not be empty, expected "active", "primary" or a screen name
    [unknown-modifier] unknown modifier "{ $modifier }" in "{ $shortcut }"
    [missing-key] missing key in "{ $shortcut }"
    [unknown-key-name] unknown key "{ $key }" in "{ $shortcut }"
    [unknown-action] unknown action "{ $action }"
    [sequence-prefix] a key cannot be both a shortcut and the start of a sequence: "{ $shortcut }"
    [escape-reserved] "Escape" cancels sequences and modes, it cannot be bound there
    [sequence-in-mode] a mode only takes single keys
    [unknown-mode] unknown mode "{ $mode }"
    [mode-name] a mode name only has unaccented letters, digits and "_"
    [color-not-string] expected a "#rrggbb" string
    [not-a-color] `{ $text }` is not a "#rrggbb" colour
    [not-a-tab-color] `{ $text }` is not red, green, yellow, blue, magenta, cyan or a "#rrggbb" colour
    [variable-name] not a variable name
    [header-name] not an HTTP header name
    [header-reserved] Graphene writes this header itself
    [header-secret] its value is secret and cannot be written in clear
    [header-value] only unaccented characters on one line
    [header-twice] this header is already set, whatever its case
    [model-list] a list of tables, each with a name and, if wanted, images = true or false
    [model-twice] this model is already listed
    [header-list] expected a list of header names
    [font-size] a size from { $min } to { $max }, or a signed string such as "+2"
    [number-range] a number from { $min } to { $max }
    [not-one-of] invalid value "{ $value }", expected one of { $expected }
    [provider-name] a provider name only has unaccented letters, digits, "-" and "_"
    [base-url] expected an https:// address without a user name, "?" nor "#"
    [remote-http] http is only accepted for this computer, use https
   *[detail] { $detail }
}

## Settings lists

choice-startup-mode = { $mode ->
   *[default] Configured size
    [maximized] Maximised
    [remember] Size of the last window
}

## First steps window

onboarding-theme-hint = Pick the colours. The terminal behind changes at once.

## Tab colors

# These messages override whole selectors: keep branches that match en-US.
tab-color = { $color ->
    [red] Colour the tab red
    [green] Colour the tab green
    [yellow] Colour the tab yellow
    [blue] Colour the tab blue
    [magenta] Colour the tab magenta
    [cyan] Colour the tab cyan
    [custom] Colour the tab with a custom colour...
   *[default] Remove the tab colour
}
tab-color-menu = Colour
tab-group-color = { $color ->
    [red] Colour the tab group red
    [green] Colour the tab group green
    [yellow] Colour the tab group yellow
    [blue] Colour the tab group blue
    [magenta] Colour the tab group magenta
    [cyan] Colour the tab group cyan
   *[custom] Colour the tab group with a custom colour...
}
tab-group-color-heading = Group colour
tab-group-color-hint = Type a colour as #rrggbb.
tab-color-heading = Tab colour
tab-color-hint = Type a colour as #rrggbb, or leave empty for the default.
tab-color-invalid = This is not a colour: type # and six hexadecimal digits.

# Labels of the layout editor, overridden as a whole.
layout-editor = { $label ->
    [new] New layout
    [save-window] Save window…
    [no-layouts] No layout yet. Create one, or save the window you have open.
    [broken] This file has errors: fix them by hand to edit it here.
    [name-taken] A layout with this name already exists
    [add-tab] Add tab
    [remove-tab] Remove tab
    [move-tab-left] Move tab left
    [move-tab-right] Move tab right
    [tab-title] Tab title
    [tab-title-example] e.g. api
    [tab-shown] Shown when the layout opens
    [hint] Click a pane to edit it, drag a border to resize it.
    [split-right] Split right
    [split-down] Split down
    [remove-pane] Remove pane
    [pane-profile] Profile
    [default-pane-profile] Default profile
    [pane-active] Active pane
    [no-group] No group
    [new-group-name] Name of a new group
    [group-name] Group name
    [group-color] Group colour
    [group-collapsed] Collapsed when opened
   *[shell] Shell
}
