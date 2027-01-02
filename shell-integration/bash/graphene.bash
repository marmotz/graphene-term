# Graphene shell integration for bash.
#
# Graphene starts bash with --posix and ENV pointing to this file: a POSIX mode
# interactive shell reads $ENV and nothing else. This file turns POSIX mode off,
# sources the usual startup files like a regular interactive bash, then makes the shell
# tell Graphene when a command starts and ends. The prompt is never read, wrapped or
# rebuilt, and the user's dotfiles are never modified.

set +o posix
# Started with --posix, bash took the history file of sh.
[[ ${HISTFILE-} != "$HOME/.sh_history" ]] || HISTFILE=$HOME/.bash_history
if [[ -n ${GRAPHENE_BASH_ENV+set} ]]; then
  export ENV=$GRAPHENE_BASH_ENV
  unset GRAPHENE_BASH_ENV
else
  unset ENV
fi

# The session token stays in a shell variable: commands run from the shell never see it.
_graphene_token=${GRAPHENE_BLOCK_TOKEN-}
unset GRAPHENE_BLOCK_TOKEN
# Folder of these scripts, for the `ssh` function; kept like the token.
_graphene_dir=${GRAPHENE_INTEGRATION_DIR-}
unset GRAPHENE_INTEGRATION_DIR

# Graphene sets GRAPHENE_BASH_LOGIN when bash should behave as a login shell but cannot
# be one (macOS, where --rcfile and --login exclude each other).
_graphene_login=${GRAPHENE_BASH_LOGIN-}
unset GRAPHENE_BASH_LOGIN

if shopt -q login_shell || [[ $_graphene_login == 1 ]]; then
  if [[ -r /etc/profile ]]; then
    builtin source /etc/profile
  fi
  for _graphene_file in ~/.bash_profile ~/.bash_login ~/.profile; do
    if [[ -r $_graphene_file ]]; then
      builtin source "$_graphene_file"
      break
    fi
  done
  unset _graphene_file
else
  if [[ -r /etc/bash.bashrc ]]; then
    builtin source /etc/bash.bashrc
  fi
  if [[ -r ~/.bashrc ]]; then
    builtin source ~/.bashrc
  fi
fi
unset _graphene_login

if [[ -n $_graphene_token ]]; then
  _graphene_command_ran=0
  # When the running command started, in microseconds; 0 before Bash 5.
  _graphene_started=0
  # HISTCMD at the prompt: it only moves when the command line is added to the history.
  _graphene_histcmd=$HISTCMD
  # The directory at the last prompt: a command that leaves it sends `cwd` again. Kept
  # here: `_graphene_start` runs in a subshell and cannot remember anything.
  _graphene_prompt_pwd=$PWD
  # Set while one command runs in another directory (see `_graphene_enter`): the
  # directory to come back to, and the `OLDPWD` of then, unset when it was.
  _graphene_return=
  _graphene_return_oldpwd=
  _graphene_return_had_oldpwd=

  # Back from the directory of one command.
  _graphene_leave() {
    [[ -n $_graphene_return ]] || return 0
    builtin cd -- "$_graphene_return" >/dev/null 2>&1
    if [[ -n $_graphene_return_had_oldpwd ]]; then
      OLDPWD=$_graphene_return_oldpwd
    else
      unset OLDPWD
    fi
    _graphene_return=
  }

  # The current directory, before each prompt and each command.
  _graphene_cwd() {
    local cwd=
    cwd=$(builtin printf '%s' "$PWD" | command base64 2>/dev/null | command tr -d '\r\n')
    builtin printf '\e]6973;%s;cwd;%s\e\\' "$_graphene_token" "$cwd"
  }

  # PATH and the editor variables, before each command: Graphene starts the editor of
  # a clicked path with them. Raw values, no process per command; empty when unset, and
  # not sent with a control character.
  _graphene_env() {
    local name value
    for name in PATH VISUAL EDITOR; do
      value=${!name-}
      [[ $value == *[[:cntrl:]]* ]] \
        || builtin printf '\e]6973;%s;env;%s=%s\e\\' "$_graphene_token" "$name" "$value"
    done
  }

  # First PROMPT_COMMAND entry: reports the status of the command that just ended. Like
  # fish: no command end for an empty command line, nor before the first prompt. Then
  # `prompt`: readline is about to read a command line, the rich input editor of
  # Graphene may send its key sequences.
  _graphene_prompt() {
    local ret=$?
    if [[ -n ${_graphene_in_prompt+set} ]]; then
      _graphene_in_prompt=1
    fi
    if ((_graphene_command_ran)); then
      _graphene_command_ran=0
      [[ $PWD == "$_graphene_prompt_pwd" ]] || _graphene_cwd
      if ((_graphene_started)); then
        # EPOCHREALTIME always has six decimals; its separator follows the locale.
        local ms=$(((10#0${EPOCHREALTIME//[^0-9]/} - _graphene_started) / 1000))
        _graphene_started=0
        ((ms < 0)) || builtin printf '\e]6973;%s;duration;%s\e\\' "$_graphene_token" "$ms"
      fi
      builtin printf '\e]6973;%s;end;%s\e\\' "$_graphene_token" "$ret"
    fi
    _graphene_leave
    _graphene_prompt_pwd=$PWD
    _graphene_cwd
    _graphene_continued=
    if [[ $_graphene_rich_input == 1 ]]; then
      local flags=
      # `run`: Graphene may put the typed line aside and run a command. It needs
      # bracketed paste, whose start says that readline reads, to time the `restore`,
      # and PS2 expansions, which tell a continuation line.
      if shopt -q promptvars \
        && [[ $(builtin bind -v 2>/dev/null) == *'set enable-bracketed-paste on'* ]]; then
        flags=';run;rundir'
        [[ ${PS2-} == *_graphene_continued=1* ]] \
          || PS2="${PS2-}"'${_graphene_unset[_graphene_continued=1]-}'
        [[ -z ${_graphene_stashed+set} ]] || flags+=';restore'
      fi
      builtin printf '\e]6973;%s;prompt%s\e\\' "$_graphene_token" "$flags"
    fi
    _graphene_histcmd=$HISTCMD
    return "$ret"
  }

  # When the command starts, in Unix seconds, before its `start`. Nothing before Bash
  # 4.2, which cannot read the clock without a process.
  _graphene_time() {
    local now=
    if ((BASH_VERSINFO[0] >= 5)); then
      now=${EPOCHSECONDS-}
    elif ((BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 2)); then
      builtin printf -v now '%(%s)T' -1
    fi
    [[ -z $now ]] || builtin printf '\e]6973;%s;time;%s\e\\' "$_graphene_token" "$now"
  }

  # Run by PS0 in a subshell: sends the command line, read back from the history. It is
  # empty when the line was not added (history off, ignorespace, ignoredups), since the
  # last entry is then an older command.
  _graphene_start() {
    local entry= encoded=
    if [[ $HISTCMD != "$_graphene_histcmd" ]]; then
      entry=$(HISTTIMEFORMAT= builtin history 1)
      # "  42  command", or "  42* command" for an edited entry.
      if [[ $entry =~ ^\ *[0-9]+\*?\ \ ?(.*)$ ]]; then
        entry=${BASH_REMATCH[1]}
      else
        entry=
      fi
      encoded=$(builtin printf '%s' "$entry" | command base64 2>/dev/null | command tr -d '\r\n')
    fi
    _graphene_env
    _graphene_cwd
    _graphene_time
    builtin printf '\e]6973;%s;start;%s\e\\' "$_graphene_token" "$encoded"
  }
  _graphene_start_text() {
    local encoded=
    encoded=$(builtin printf '%s' "$1" | command base64 2>/dev/null | command tr -d '\r\n')
    _graphene_env
    _graphene_cwd
    _graphene_time
    builtin printf '\e]6973;%s;start;%s\e\\' "$_graphene_token" "$encoded"
  }

  # `ssh` keeps the integration on the remote host; `command ssh` bypasses it. A
  # function of the user wins. The `function` form ignores an `ssh` alias.
  if [[ -n $_graphene_dir ]] && ! declare -F ssh >/dev/null; then
    function ssh {
      GRAPHENE_BLOCK_TOKEN=$_graphene_token GRAPHENE_INTEGRATION_DIR=$_graphene_dir \
        command sh "$_graphene_dir/ssh/graphene-ssh" "$@"
    }
  fi

  # A `bash`, `zsh` or `fish` typed here keeps the integration, and so does a shell
  # opened by `sudo`, `su`, `docker` or `podman`; `command bash` bypasses it. A function of
  # the user wins. The script says whether the arguments are those of an interactive
  # shell, anything else runs untouched.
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
  if [[ -n $_graphene_dir ]]; then
    for _graphene_name in bash zsh fish sudo su docker podman; do
      case $_graphene_name in
        su | sudo) _graphene_script=graphene-$_graphene_name ;;
        docker | podman) _graphene_script=graphene-docker ;;
        *) _graphene_script=graphene-shell ;;
      esac
      if ! declare -F "$_graphene_name" >/dev/null && type -P "$_graphene_name" >/dev/null; then
        eval "function $_graphene_name { _graphene_wrap $_graphene_script $_graphene_name \"\$@\"; }"
      fi
    done
    unset _graphene_name _graphene_script
  fi

  _graphene_user_prompt_command=${PROMPT_COMMAND-}
  _graphene_prompt_command_decl=$(declare -p PROMPT_COMMAND 2>/dev/null || :)
  if [[ $_graphene_prompt_command_decl == "declare -a PROMPT_COMMAND="* ]]; then
    PROMPT_COMMAND=(_graphene_prompt "${PROMPT_COMMAND[@]}")
  else
    PROMPT_COMMAND="_graphene_prompt${PROMPT_COMMAND:+$'\n'$PROMPT_COMMAND}"
  fi
  unset _graphene_prompt_command_decl

  # PS0 (Bash 4.4+) is shown when a command line is read, empty ones excepted. Older
  # system Bash versions, including macOS's Bash 3.2, use DEBUG to report the first
  # command after each prompt instead. Their Readline cannot run Graphene's editor
  # callbacks, so keep command blocks but leave prompt editing to the shell.
  _graphene_rich_input=1
  if [[ ${GRAPHENE_BASH_DEBUG_FALLBACK-} != 1 ]] \
    && ((BASH_VERSINFO[0] > 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] >= 4))); then
    # The arithmetic of the subscript runs in the shell itself, not in the subshell
    # of `_graphene_start`: it keeps the flag and, from Bash 5, the start time.
    if ((BASH_VERSINFO[0] >= 5)); then
      PS0="${PS0-}"'${_graphene_unset[_graphene_command_ran=1,_graphene_started=10#0${EPOCHREALTIME//[^0-9]/}]-}$(_graphene_start)'
    else
      PS0="${PS0-}"'${_graphene_unset[_graphene_command_ran=1]-}$(_graphene_start)'
    fi
  else
    _graphene_rich_input=0
    _graphene_in_prompt=0
    _graphene_debug() {
      ((BASH_SUBSHELL == 0)) || return 0
      [[ $_graphene_in_prompt == 1 || $_graphene_command_ran == 1 ]] && return 0
      [[ $BASH_COMMAND == _graphene_prompt* || $BASH_COMMAND == _graphene_prompt_ready* ]] && return 0
      [[ -n $_graphene_user_prompt_command
        && $_graphene_user_prompt_command == *"$BASH_COMMAND"* ]] && return 0
      _graphene_command_ran=1
      _graphene_start_text "$BASH_COMMAND"
    }
    _graphene_prompt_ready() {
      _graphene_in_prompt=0
    }
    PROMPT_COMMAND=$PROMPT_COMMAND$'\n'_graphene_prompt_ready
    _graphene_install_debug_trap=1
  fi

  # Rich input editor: Graphene sends private sequences (CSI <code> u, code points from
  # the Unicode private use area) for the editor moves, mirrored from
  # src/input_editor.rs. Every move is passive and clamped at the buffer ends.
  # READLINE_POINT counts characters like ${#READLINE_LINE} (see docs/dev/decisions.md).
  _graphene_char_left() {
    ((READLINE_POINT > 0)) && READLINE_POINT=$((READLINE_POINT - 1))
    return 0
  }
  _graphene_char_right() {
    ((READLINE_POINT < ${#READLINE_LINE})) && READLINE_POINT=$((READLINE_POINT + 1))
    return 0
  }
  # Start of the next word, as zsh's forward-word (readline's stops at the word end):
  # skip the rest of the word, then the separators. Readline words are alphanumeric.
  _graphene_word_right() {
    local p=$READLINE_POINT n=${#READLINE_LINE}
    while ((p < n)) && [[ ${READLINE_LINE:p:1} == [[:alnum:]] ]]; do ((p++)); done
    while ((p < n)) && [[ ${READLINE_LINE:p:1} != [[:alnum:]] ]]; do ((p++)); done
    READLINE_POINT=$p
    return 0
  }
  # Column of the cursor in its line: characters since the previous newline.
  _graphene_column() {
    local before=${READLINE_LINE:0:READLINE_POINT}
    local line=${before##*$'\n'}
    _graphene_col=${#line}
  }
  _graphene_line_start() {
    _graphene_column
    READLINE_POINT=$((READLINE_POINT - _graphene_col))
  }
  _graphene_line_end() {
    local after=${READLINE_LINE:READLINE_POINT}
    local line=${after%%$'\n'*}
    READLINE_POINT=$((READLINE_POINT + ${#line}))
  }
  # Same column on the previous line, clamped to its length; nothing on the first line.
  _graphene_line_up() {
    _graphene_column
    local start=$((READLINE_POINT - _graphene_col))
    ((start > 0)) || return 0
    local before=${READLINE_LINE:0:start-1}
    local line=${before##*$'\n'}
    local col=$((_graphene_col < ${#line} ? _graphene_col : ${#line}))
    READLINE_POINT=$((start - 1 - ${#line} + col))
  }
  # Same column on the next line, clamped to its length; nothing on the last line.
  _graphene_line_down() {
    _graphene_column
    local after=${READLINE_LINE:READLINE_POINT}
    [[ $after == *$'\n'* ]] || return 0
    local rest=${after%%$'\n'*}
    local next=$((READLINE_POINT + ${#rest} + 1))
    after=${READLINE_LINE:next}
    local line=${after%%$'\n'*}
    READLINE_POINT=$((next + (_graphene_col < ${#line} ? _graphene_col : ${#line})))
  }
  _graphene_buffer_start() {
    READLINE_POINT=0
  }
  _graphene_buffer_end() {
    READLINE_POINT=${#READLINE_LINE}
  }
  _graphene_insert_newline() {
    READLINE_LINE=${READLINE_LINE:0:READLINE_POINT}$'\n'${READLINE_LINE:READLINE_POINT}
    READLINE_POINT=$((READLINE_POINT + 1))
  }

  # Running a command from Graphene (the Execute button of the assistant): what is
  # typed is put aside, and `stashed` tells Graphene that the line is empty and takes
  # text. Only then does it send the command. After it, `prompt;restore` asks Graphene
  # for the text back: readline cannot be filled before it reads. A continuation line
  # cannot be emptied: the bell rings and nothing is sent.
  _graphene_stash() {
    if [[ -n $_graphene_continued ]]; then
      builtin printf '\a'
      return 0
    fi
    if [[ -n $READLINE_LINE ]]; then
      _graphene_stashed=$READLINE_LINE
      _graphene_stashed_point=$READLINE_POINT
    fi
    READLINE_LINE=
    READLINE_POINT=0
    builtin printf '\e]6973;%s;stashed\e\\' "$_graphene_token"
  }
  _graphene_unstash() {
    [[ -n ${_graphene_stashed+set} ]] || return 0
    if [[ -z $READLINE_LINE ]]; then
      READLINE_LINE=$_graphene_stashed
      READLINE_POINT=$_graphene_stashed_point
    else
      READLINE_LINE=$_graphene_stashed$READLINE_LINE
      READLINE_POINT=${#READLINE_LINE}
    fi
    unset _graphene_stashed _graphene_stashed_point
  }

  # Running a command in another directory: Graphene pastes it on the emptied line, and
  # `entered` answers whether the shell is there. The next prompt comes back. Readline
  # does not expand the prompt again here: it keeps showing the directory left.
  _graphene_enter() {
    if [[ -n $_graphene_continued ]]; then
      builtin printf '\a'
      return 0
    fi
    local dir=$READLINE_LINE from=$PWD oldpwd=${OLDPWD-} had_oldpwd=${OLDPWD+set}
    READLINE_LINE=
    READLINE_POINT=0
    # Tested first: `cdspell` would go to a directory of a close name.
    if [[ -d $dir ]] && builtin cd -- "$dir" >/dev/null 2>&1; then
      if [[ -z $_graphene_return ]]; then
        _graphene_return=$from
        _graphene_return_oldpwd=$oldpwd
        _graphene_return_had_oldpwd=$had_oldpwd
      fi
      _graphene_prompt_pwd=$PWD
      _graphene_cwd
      builtin printf '\e]6973;%s;entered;ok\e\\' "$_graphene_token"
    else
      builtin printf '\e]6973;%s;entered;fail\e\\' "$_graphene_token"
    fi
  }

  if [[ $_graphene_rich_input == 1 ]]; then
    for _graphene_keymap in emacs vi-insert; do
      {
        builtin bind -m "$_graphene_keymap" -x '"\e[59150u": _graphene_stash'
        builtin bind -m "$_graphene_keymap" -x '"\e[59151u": _graphene_unstash'
        builtin bind -m "$_graphene_keymap" -x '"\e[59152u": _graphene_enter'
      } 2>/dev/null
    done
    {
      # In vi command mode, the command would be read as vi commands: insert first.
      builtin bind -m vi-command '"\e[59150u": "i\e[59150u"'
      builtin bind -m vi-command -x '"\e[59151u": _graphene_unstash'
    } 2>/dev/null
    for _graphene_keymap in emacs vi-insert; do
      {
        builtin bind -m "$_graphene_keymap" -x '"\e[59136u": _graphene_char_left'
        builtin bind -m "$_graphene_keymap" -x '"\e[59137u": _graphene_char_right'
        builtin bind -m "$_graphene_keymap" '"\e[59138u": backward-word'
        builtin bind -m "$_graphene_keymap" -x '"\e[59139u": _graphene_word_right'
        builtin bind -m "$_graphene_keymap" '"\e[59140u": backward-kill-word'
        builtin bind -m "$_graphene_keymap" '"\e[59141u": kill-word'
        builtin bind -m "$_graphene_keymap" -x '"\e[59142u": _graphene_line_start'
        builtin bind -m "$_graphene_keymap" -x '"\e[59143u": _graphene_line_end'
        builtin bind -m "$_graphene_keymap" -x '"\e[59144u": _graphene_line_up'
        builtin bind -m "$_graphene_keymap" -x '"\e[59145u": _graphene_line_down'
        builtin bind -m "$_graphene_keymap" -x '"\e[59146u": _graphene_buffer_start'
        builtin bind -m "$_graphene_keymap" -x '"\e[59147u": _graphene_buffer_end'
        builtin bind -m "$_graphene_keymap" -x '"\e[59148u": _graphene_insert_newline'
        # Readline's forward-word already stops at the end of the word.
        builtin bind -m "$_graphene_keymap" '"\e[59149u": forward-word'
      } 2>/dev/null
    done
    unset _graphene_keymap
  fi
  if [[ -n ${_graphene_install_debug_trap-} ]]; then
    unset GRAPHENE_BASH_DEBUG_FALLBACK _graphene_install_debug_trap
    trap '_graphene_debug' DEBUG
  fi
fi
