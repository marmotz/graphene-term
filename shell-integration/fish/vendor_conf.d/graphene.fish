# Graphene shell integration for fish.
#
# Graphene prepends the parent of this folder's `fish` directory to XDG_DATA_DIRS, so
# fish sources this file as vendor configuration. It makes the interactive shell tell
# Graphene when a command starts and ends; fish's own OSC 133 marks are ignored. The
# prompt is never read, wrapped or rebuilt, and the user's dotfiles are never modified.

if set -q GRAPHENE_XDG_DATA_DIRS
    set -gx XDG_DATA_DIRS $GRAPHENE_XDG_DATA_DIRS
    set -e GRAPHENE_XDG_DATA_DIRS
else
    set -e XDG_DATA_DIRS
end

# The session token stays in a shell variable: commands run from the shell never see it.
if set -q GRAPHENE_BLOCK_TOKEN
    set -g __graphene_token $GRAPHENE_BLOCK_TOKEN
    set -e GRAPHENE_BLOCK_TOKEN
end
# Folder of these scripts, for the `ssh` function; kept like the token.
if set -q GRAPHENE_INTEGRATION_DIR
    set -g __graphene_dir $GRAPHENE_INTEGRATION_DIR
    set -e GRAPHENE_INTEGRATION_DIR
end

if status is-interactive; and test -n "$__graphene_token"
    # The current directory, before each prompt and each command.
    function __graphene_cwd
        set -l cwd (printf '%s' $PWD | command base64 2>/dev/null | command tr -d '\r\n')
        printf '\e]6973;%s;cwd;%s\e\\' $__graphene_token "$cwd"
    end

    # PATH and the editor variables, before each command: Graphene starts the editor
    # of a clicked path with them. Raw values, no process per command; empty when
    # unset, and not sent with a control character. Quoting joins PATH with `:`.
    function __graphene_env
        for name in PATH VISUAL EDITOR
            set -l value "$$name"
            if not string match -qr '[[:cntrl:]]' -- $value
                printf '\e]6973;%s;env;%s=%s\e\\' $__graphene_token $name $value
            end
        end
    end

    # Back from the directory of one command (see `__graphene_enter`).
    function __graphene_leave
        set -q __graphene_return; or return
        builtin cd -- $__graphene_return 2>/dev/null
        set -e __graphene_return
    end

    # $argv is the command line. Not emitted for an empty one.
    function __graphene_preexec --on-event fish_preexec
        set -l encoded (printf '%s' $argv | command base64 -w0 2>/dev/null)
        __graphene_env
        __graphene_cwd
        set -l now (command date +%s 2>/dev/null)
        printf '\e]6973;%s;time;%s\e\\' $__graphene_token "$now"
        printf '\e]6973;%s;start;%s\e\\' $__graphene_token "$encoded"
    end

    # CMD_DURATION is in milliseconds.
    function __graphene_postexec --on-event fish_postexec
        set -l ret $status
        # The command left the directory of the prompt.
        if test "$PWD" != "$__graphene_prompt_pwd"
            __graphene_cwd
        end
        printf '\e]6973;%s;duration;%s\e\\' $__graphene_token $CMD_DURATION
        printf '\e]6973;%s;end;%s\e\\' $__graphene_token $ret
        __graphene_leave
    end

    # The line editor is about to read a command line: the rich input editor of
    # Graphene may send its key sequences. `indented`: fish indents the next lines of a
    # command by the width of the prompt, blanks that are not part of the command.
    function __graphene_prompt --on-event fish_prompt
        # No command ran there: no `postexec` came back.
        __graphene_leave
        set -g __graphene_prompt_pwd $PWD
        __graphene_cwd
        printf '\e]6973;%s;prompt;indented;run;rundir\e\\' $__graphene_token
    end

    # `ssh` keeps the integration on the remote host; `command ssh` bypasses it. A
    # function of the user wins.
    if test -n "$__graphene_dir"; and not functions -q ssh
        function ssh --wraps ssh --description 'ssh with the Graphene shell integration'
            GRAPHENE_BLOCK_TOKEN=$__graphene_token GRAPHENE_INTEGRATION_DIR=$__graphene_dir \
                command sh $__graphene_dir/ssh/graphene-ssh $argv
        end
    end

    # A `bash`, `zsh` or `fish` typed here keeps the integration, and so does a shell
    # opened by `sudo`, `su`, `docker` or `podman`; `command bash` bypasses it. The script
    # says whether the arguments are those of an interactive shell, anything else runs
    # untouched.
    function __graphene_wrap
        set -l script $argv[1]
        set -e argv[1]
        if command sh $__graphene_dir/sub/$script check $argv
            # sh may drop the exported functions of bash from the environment.
            set -l interpreter sh
            test "$argv[1]" = bash; and set interpreter bash
            GRAPHENE_BLOCK_TOKEN=$__graphene_token GRAPHENE_INTEGRATION_DIR=$__graphene_dir \
                command $interpreter $__graphene_dir/sub/$script run $argv
        else
            command $argv
        end
    end

    # Defined at the first prompt, after the user's configuration: a function of the
    # user wins.
    function __graphene_wrappers --on-event fish_prompt
        functions -e __graphene_wrappers
        test -n "$__graphene_dir"; or return
        for name in bash zsh fish sudo su docker podman
            set -l script graphene-shell
            switch $name
                case su sudo
                    set script graphene-$name
                case docker podman
                    set script graphene-docker
            end
            if not functions -q $name; and command -q $name
                function $name --inherit-variable name --inherit-variable script
                    __graphene_wrap $script $name $argv
                end
            end
        end
    end

    # Rich input editor: Graphene sends private sequences (CSI <code> u, code points
    # from the Unicode private use area) for the editor moves, mirrored from
    # src/input_editor.rs. Every move is passive: clamped at the buffer ends and never
    # accepting the autosuggestion.

    # Runs a forward input function only when the cursor is not at the end of the
    # buffer, the only place the autosuggestion shows: there forward-word, kill-word,
    # end-of-line and end-of-buffer would accept it.
    function __graphene_forward --argument-names input_function
        set -l pos (commandline -C)
        commandline -C 2147483647
        set -l last (commandline -C)
        commandline -C $pos
        if test $pos -lt $last
            commandline -f $input_function
        end
    end

    # Running a command from Graphene (the Execute button of the assistant): what is
    # typed is put aside, and `stashed` tells Graphene that the line is empty and takes
    # text. Only then does it send the command. The next command line gets the text
    # back. In the search or the completion pager, the bell rings and nothing is sent.
    function __graphene_stash
        if commandline --search-mode; or commandline --paging-mode
            printf '\a'
            return
        end
        set -l typed (commandline | string collect --no-trim-newlines --allow-empty)
        set typed (string replace -r '\n$' '' -- $typed | string collect --no-trim-newlines --allow-empty)
        if test -n "$typed"
            set -g __graphene_stashed $typed
            set -g __graphene_stashed_cursor (commandline -C)
        end
        commandline -r ''
        # In vi normal mode, the command would be read as vi commands.
        if test "$fish_key_bindings" != fish_default_key_bindings; and contains -- $fish_bind_mode default visual replace replace_one
            set fish_bind_mode insert
            commandline -f repaint-mode
        end
        printf '\e]6973;%s;stashed\e\\' $__graphene_token
    end

    # Running a command in another directory: Graphene pastes it on the emptied line,
    # and `entered` answers whether the shell is there. `builtin cd` leaves the
    # directory history of `cd` alone. The next command line comes back.
    function __graphene_enter
        if commandline --search-mode; or commandline --paging-mode
            printf '\a'
            return
        end
        set -l dir (commandline | string collect)
        commandline -r ''
        set -l from $PWD
        if test -d "$dir"; and builtin cd -- $dir 2>/dev/null
            set -q __graphene_return; or set -g __graphene_return $from
            set -g __graphene_prompt_pwd $PWD
            __graphene_cwd
            printf '\e]6973;%s;entered;ok\e\\' $__graphene_token
            commandline -f repaint
        else
            printf '\e]6973;%s;entered;fail\e\\' $__graphene_token
        end
    end

    function __graphene_unstash --on-event fish_prompt
        set -q __graphene_stashed; or return
        commandline -r -- $__graphene_stashed
        commandline -C $__graphene_stashed_cursor
        set -e __graphene_stashed
    end

    function __graphene_bind
        # The -passive functions come with fish 4.0.
        set -l left backward-char
        set -l right '__graphene_forward forward-char'
        if contains -- backward-char-passive (bind --function-names)
            set left backward-char-passive
            set right forward-char-passive
        end
        # Raw sequences starting with \e keep the old bind syntax in fish 4.
        for mode in default insert visual replace replace_one
            bind -M $mode \e\[59150u __graphene_stash
            # Asked for the line back when no next prompt gives it.
            bind -M $mode \e\[59151u __graphene_unstash
        end
        for mode in default insert
            bind -M $mode \e\[59152u __graphene_enter
            bind -M $mode \e\[59136u $left
            bind -M $mode \e\[59137u $right
            bind -M $mode \e\[59138u backward-word
            # forward-word stops at the word end: forward-word-vi reaches the start of
            # the next word.
            bind -M $mode \e\[59139u '__graphene_forward forward-word-vi'
            bind -M $mode \e\[59140u backward-kill-word
            bind -M $mode \e\[59141u '__graphene_forward kill-word'
            bind -M $mode \e\[59142u beginning-of-line
            bind -M $mode \e\[59143u '__graphene_forward end-of-line'
            bind -M $mode \e\[59144u up-line
            bind -M $mode \e\[59145u down-line
            bind -M $mode \e\[59146u beginning-of-buffer
            bind -M $mode \e\[59147u '__graphene_forward end-of-buffer'
            bind -M $mode \e\[59148u 'commandline -i \n'
            # forward-word already stops at the end of the word (forward-word-end
            # stops on its last character).
            bind -M $mode \e\[59149u '__graphene_forward forward-word'
        end
    end

    # Before each prompt, after the user's configuration: switching key bindings
    # (fish_vi_key_bindings, fish_key_bindings) erases them, so bind again when gone.
    function __graphene_rebind --on-event fish_prompt
        if not bind -M default \e\[59150u >/dev/null 2>&1
            __graphene_bind
        end
    end
end
