# Graphene shell integration for zsh.
#
# Graphene starts zsh with ZDOTDIR pointing to this folder, so this file runs first.
# It restores the user's ZDOTDIR, sources the user's .zshenv, then makes the
# interactive shell tell Graphene when a command starts and ends. The prompt is never
# read, wrapped or rebuilt, and the user's dotfiles are never modified.

if [[ -n ${GRAPHENE_ZDOTDIR+set} ]]; then
  ZDOTDIR=$GRAPHENE_ZDOTDIR
  unset GRAPHENE_ZDOTDIR
else
  unset ZDOTDIR
fi

# The session token stays in a shell variable: commands run from the shell never see it.
typeset -g _graphene_token=${GRAPHENE_BLOCK_TOKEN-}
unset GRAPHENE_BLOCK_TOKEN
# Folder of these scripts, for the `ssh` function; kept like the token.
typeset -g _graphene_dir=${GRAPHENE_INTEGRATION_DIR-}
unset GRAPHENE_INTEGRATION_DIR

if [[ -f ${ZDOTDIR:-$HOME}/.zshenv ]]; then
  builtin source -- "${ZDOTDIR:-$HOME}/.zshenv"
fi

if [[ -o interactive && -n $_graphene_token ]]; then
  # Set by preexec: a command ran since the last prompt.
  typeset -gi _graphene_command_ran=0
  # Set once the first prompt is signalled.
  typeset -gi _graphene_prompted=0
  # Set by zle-line-finish: the line editor returned a command line, maybe empty.
  # Ctrl+C at the prompt leaves it unset.
  typeset -gi _graphene_line_finished=0
  # When the running command started, in seconds; 0 without zsh/datetime.
  zmodload -F zsh/datetime p:EPOCHREALTIME p:EPOCHSECONDS 2>/dev/null
  typeset -gF _graphene_started=0
  # The directory at the last prompt: a command that leaves it sends `cwd` again.
  typeset -g _graphene_prompt_pwd=$PWD
  # Set while one command runs in another directory (see `_graphene_enter`): the
  # directory to come back to, and the `OLDPWD` of then.
  typeset -g _graphene_return=''
  typeset -g _graphene_return_oldpwd=''

  # Back from the directory of one command, without the directory hooks.
  _graphene_leave() {
    [[ -n $_graphene_return ]] || return 0
    setopt localoptions no_auto_pushd
    builtin cd -q -- $_graphene_return 2>/dev/null
    OLDPWD=$_graphene_return_oldpwd
    _graphene_return=''
  }

  # The current directory, before each prompt and each command.
  _graphene_cwd() {
    local cwd
    cwd=$(builtin print -rn -- "$PWD" | command base64 2>/dev/null | command tr -d '\r\n')
    builtin print -rn -- $'\e]6973;'"$_graphene_token;cwd;$cwd"$'\e\\'
  }

  # PATH and the editor variables, before each command: Graphene starts the editor of
  # a clicked path with them. Raw values, no process per command; empty when unset, and
  # not sent with a control character.
  _graphene_env() {
    local name value
    for name in PATH VISUAL EDITOR; do
      value=${(P)name-}
      [[ $value == *[[:cntrl:]]* ]] \
        || builtin print -rn -- $'\e]6973;'"$_graphene_token;env;$name=$value"$'\e\\'
    done
  }

  # Like fish: no command end for an empty command line, nor before the first prompt.
  # A command line abandoned with Ctrl+C sends `cancel` instead. Then `prompt`: the
  # line editor is about to read a command line, the rich input editor of Graphene
  # may send its key sequences.
  _graphene_precmd() {
    local ret=$?
    if (( _graphene_command_ran )); then
      _graphene_command_ran=0
      [[ $PWD == $_graphene_prompt_pwd ]] || _graphene_cwd
      if (( _graphene_started > 0 )); then
        local -i ms=$(( (EPOCHREALTIME - _graphene_started) * 1000 ))
        _graphene_started=0
        (( ms < 0 )) || builtin print -rn -- $'\e]6973;'"$_graphene_token;duration;$ms"$'\e\\'
      fi
      builtin print -rn -- $'\e]6973;'"$_graphene_token;end;$ret"$'\e\\'
    elif (( _graphene_prompted && ! _graphene_line_finished )); then
      builtin print -rn -- $'\e]6973;'"$_graphene_token;cancel"$'\e\\'
    fi
    _graphene_leave
    _graphene_prompted=1
    _graphene_line_finished=0
    _graphene_prompt_pwd=$PWD
    _graphene_cwd
    builtin print -rn -- $'\e]6973;'"$_graphene_token;prompt;run;rundir"$'\e\\'
    return $ret
  }

  typeset -gi _graphene_hooked=0
  # Returns 0: a failing hook widget stops the other zle-line-finish hooks.
  _graphene_line_finish() { _graphene_line_finished=1; return 0 }

  # $1 is the command line as typed, empty when the history is off.
  _graphene_preexec() {
    _graphene_command_ran=1
    local encoded
    encoded=$(builtin print -rn -- "$1" | command base64 -w0 2>/dev/null)
    _graphene_env
    _graphene_cwd
    [[ -z ${EPOCHSECONDS-} ]] \
      || builtin print -rn -- $'\e]6973;'"$_graphene_token;time;$EPOCHSECONDS"$'\e\\'
    builtin print -rn -- $'\e]6973;'"$_graphene_token;start;$encoded"$'\e\\'
    # Last, so that the time spent in this hook does not count.
    _graphene_started=${EPOCHREALTIME:-0}
  }

  # Rich input editor: Graphene sends private sequences (CSI <code> u, code points from
  # the Unicode private use area) for the editor moves, mirrored from
  # src/input_editor.rs. Every move is passive: clamped at the buffer ends and never
  # accepting an autosuggestion. The widgets call the builtin (dot) widgets, which
  # plugins such as zsh-autosuggestions do not wrap.
  _graphene_char_left() { (( CURSOR > 0 )) && CURSOR=$(( CURSOR - 1 )); return 0 }
  _graphene_char_right() { (( CURSOR < $#BUFFER )) && CURSOR=$(( CURSOR + 1 )); return 0 }
  _graphene_word_left() { zle .backward-word; return 0 }
  _graphene_word_right() { zle .forward-word; return 0 }
  _graphene_word_end() { zle .emacs-forward-word; return 0 }
  _graphene_delete_word_left() { zle .backward-kill-word; return 0 }
  _graphene_delete_word_right() { zle .kill-word; return 0 }
  _graphene_line_start() { zle .beginning-of-line; return 0 }
  _graphene_line_end() { zle .end-of-line; return 0 }
  # up-line / down-line stay in the buffer: no history at the first or last line.
  _graphene_line_up() { zle .up-line; return 0 }
  _graphene_line_down() { zle .down-line; return 0 }
  _graphene_buffer_start() { CURSOR=0 }
  _graphene_buffer_end() { CURSOR=$#BUFFER }
  _graphene_insert_newline() { LBUFFER+=$'\n' }

  # Running a command from Graphene (the Execute button of the assistant): what is typed
  # is put aside, and `stashed` tells Graphene that the line is empty and takes text.
  # Only then does it send the command. The next command line gets the text back. A
  # continuation line cannot be emptied: the bell rings and nothing is sent.
  typeset -gi _graphene_stash_set=0
  _graphene_stash() {
    if [[ $CONTEXT != start ]]; then
      zle .beep
      return 0
    fi
    if [[ -n $BUFFER ]]; then
      _graphene_stash_set=1
      typeset -g _graphene_stashed=$BUFFER
      typeset -gi _graphene_stashed_cursor=$CURSOR
    fi
    BUFFER=''
    REGION_ACTIVE=0
    # A command sent in vi command mode would be read as vi commands.
    [[ $KEYMAP == (vicmd|visual|viopp) ]] && zle -K main
    zle -R
    builtin print -rn -- $'\e]6973;'"$_graphene_token;stashed"$'\e\\' >$TTY
    return 0
  }
  _graphene_unstash() {
    (( _graphene_stash_set )) && [[ $CONTEXT == start ]] || return 0
    _graphene_stash_set=0
    if [[ -z $BUFFER ]]; then
      BUFFER=$_graphene_stashed
      CURSOR=$_graphene_stashed_cursor
    else
      BUFFER=$_graphene_stashed$BUFFER
      CURSOR=$#BUFFER
    fi
    unset _graphene_stashed
    return 0
  }

  # Running a command in another directory: Graphene pastes it on the emptied line, and
  # `entered` answers whether the shell is there. The next prompt comes back.
  _graphene_enter() {
    if [[ $CONTEXT != start ]]; then
      zle .beep
      return 0
    fi
    setopt localoptions no_auto_pushd
    local dir=$BUFFER from=$PWD oldpwd=${OLDPWD-}
    BUFFER=''
    if [[ -d $dir ]] && builtin cd -q -- $dir 2>/dev/null; then
      if [[ -z $_graphene_return ]]; then
        _graphene_return=$from
        _graphene_return_oldpwd=$oldpwd
      fi
      _graphene_prompt_pwd=$PWD
      _graphene_cwd >$TTY
      builtin print -rn -- $'\e]6973;'"$_graphene_token;entered;ok"$'\e\\' >$TTY
      zle reset-prompt
    else
      builtin print -rn -- $'\e]6973;'"$_graphene_token;entered;fail"$'\e\\' >$TTY
      zle -R
    fi
    return 0
  }

  typeset -ga _graphene_bindings=(
    $'\e[59136u' _graphene_char_left
    $'\e[59137u' _graphene_char_right
    $'\e[59138u' _graphene_word_left
    $'\e[59139u' _graphene_word_right
    $'\e[59140u' _graphene_delete_word_left
    $'\e[59141u' _graphene_delete_word_right
    $'\e[59142u' _graphene_line_start
    $'\e[59143u' _graphene_line_end
    $'\e[59144u' _graphene_line_up
    $'\e[59145u' _graphene_line_down
    $'\e[59146u' _graphene_buffer_start
    $'\e[59147u' _graphene_buffer_end
    $'\e[59148u' _graphene_insert_newline
    $'\e[59149u' _graphene_word_end
  )

  # A `bash`, `zsh` or `fish` typed here keeps the integration, and so does a shell
  # opened by `sudo`, `su`, `docker` or `podman`; `command bash` bypasses it. The script
  # says whether the arguments are those of an interactive shell, anything else runs
  # untouched.
  _graphene_wrap() {
    local script=$1 interpreter=sh
    shift
    if command sh "$_graphene_dir/sub/$script" check "$@"; then
      # sh may drop the exported functions of bash from the environment.
      [[ $1 != bash ]] || interpreter=bash
      GRAPHENE_BLOCK_TOKEN=$_graphene_token GRAPHENE_INTEGRATION_DIR=$_graphene_dir \
        command "$interpreter" "$_graphene_dir/sub/$script" run "$@"
    else
      command "$@"
    fi
  }
  # Defined at the first prompt, once the user's files have set PATH: a function of
  # the user wins, and their files see the commands as they are.
  _graphene_wrappers() {
    [[ -n $_graphene_dir ]] || return 0
    local name script
    for name in bash zsh fish sudo su docker podman; do
      case $name in
        su | sudo) script=graphene-$name ;;
        docker | podman) script=graphene-docker ;;
        *) script=graphene-shell ;;
      esac
      (( $+functions[$name] || ! $+commands[$name] )) \
        || eval "function $name { _graphene_wrap $script $name \"\$@\" }"
    done
  }

  # Run before each prompt, after the user's files: a keymap reset by the user's
  # configuration or a plugin gets the bindings back.
  _graphene_bind() {
    local seq widget keymap
    # Through add-zle-hook-widget, which keeps the hooks of the user and of plugins.
    if (( ! _graphene_hooked )); then
      _graphene_hooked=1
      _graphene_wrappers
      builtin zle -N _graphene_line_finish
      builtin autoload -Uz add-zle-hook-widget
      add-zle-hook-widget line-finish _graphene_line_finish
      builtin zle -N _graphene_unstash
      add-zle-hook-widget line-init _graphene_unstash
    fi
    builtin zle -N _graphene_stash
    builtin zle -N _graphene_enter
    for keymap in emacs viins vicmd; do
      builtin bindkey -M $keymap $'\e[59150u' _graphene_stash
      # Asked for the line back when no next prompt gives it.
      builtin bindkey -M $keymap $'\e[59151u' _graphene_unstash
    done
    for keymap in emacs viins; do
      builtin bindkey -M $keymap $'\e[59152u' _graphene_enter
    done
    for seq widget in "${_graphene_bindings[@]}"; do
      builtin zle -N $widget
      for keymap in emacs viins; do
        builtin bindkey -M $keymap $seq $widget
      done
    done
  }

  # `ssh` keeps the integration on the remote host; `command ssh` bypasses it. A
  # function of the user wins (.zshrc runs later). The `function` form ignores an
  # `ssh` alias.
  if [[ -n $_graphene_dir ]] && (( ! $+functions[ssh] )); then
    function ssh {
      GRAPHENE_BLOCK_TOKEN=$_graphene_token GRAPHENE_INTEGRATION_DIR=$_graphene_dir \
        command sh "$_graphene_dir/ssh/graphene-ssh" "$@"
    }
  fi

  typeset -ga precmd_functions preexec_functions
  precmd_functions+=(_graphene_precmd _graphene_bind)
  preexec_functions+=(_graphene_preexec)
fi
