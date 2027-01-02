# Graphene Term: run by `sh` on the host reached through `graphene-ssh`.
#
# Given graphene_token, graphene_id, graphene_mode (cache or ephemeral), graphene_host
# (base64), graphene_package and graphene_b64d (the decoding option of base64), it
# writes the integration scripts, signals `enter` and starts the login shell of the user
# with them. Without them, it signals `unsupported` and starts the plain shell.
#
# The wrappers of sub/common.sh run it too, with graphene_quiet (no `unsupported`),
# graphene_shell and graphene_login for the shell to start. The positional parameters
# are given to that shell. graphene_subshells=0 turns the wrappers off there. For another
# user of this machine, graphene_source is a folder holding the scripts, which replaces
# graphene_package and graphene_b64d, in ephemeral mode.

graphene_signal() {
  printf '\033]6973;%s;%s\033\\' "$graphene_token" "$1"
}

graphene_b64() {
  printf '%s' "$1" | base64 | tr -d '\r\n'
}

graphene_shell=${graphene_shell:-${SHELL:-/bin/sh}}
graphene_name=${graphene_shell##*/}
graphene_login=${graphene_login:-1}

# No blocks here, for the reason $1.
graphene_unsupported() {
  graphene_reason=$1
  shift
  [ -n "${graphene_quiet-}" ] ||
    graphene_signal "unsupported;$graphene_host;$(graphene_b64 "$graphene_reason")"
  [ "$graphene_login" != 1 ] || exec "$graphene_shell" -l "$@"
  exec "$graphene_shell" "$@"
}

case $graphene_name in
  zsh | bash | fish) ;;
  *) graphene_unsupported "shell $graphene_name" "$@" ;;
esac

# The fingerprint of the scripts names their cache folder.
if [ -n "${graphene_source-}" ]; then
  graphene_version=0
else
  graphene_version=$(printf '%s\n' "$graphene_package" | tr ';' '\n' |
    sed -n 's/^version //p' | base64 "$graphene_b64d")
fi
case $graphene_version in
  '' | *[!0-9a-f]*) graphene_unsupported package "$@" ;;
esac

# Writes the scripts under $1.
graphene_unpack() {
  if [ -n "${graphene_source-}" ]; then
    cp -R "$graphene_source/." "$1"
    return
  fi
  printf '%s\n' "$graphene_package" | tr ';' '\n' | while read -r file data; do
    [ -n "$file" ] || continue
    mkdir -p "$1/$(dirname "$file")" || exit 1
    printf '%s' "$data" | base64 "$graphene_b64d" >"$1/$file" || exit 1
  done
}

# The user's umask comes back before the shell starts.
graphene_umask=$(umask)
umask 077
if [ "$graphene_mode" = cache ]; then
  graphene_base=${XDG_CACHE_HOME:-$HOME/.cache}/graphene/shell-integration
  graphene_dir=$graphene_base/$graphene_version
  if [ ! -f "$graphene_dir/version" ]; then
    # Written aside then renamed: no shell ever reads half a script.
    graphene_tmp_name=$graphene_version.tmp-$$
    graphene_tmp=$graphene_base/$graphene_tmp_name
    rm -rf "${graphene_tmp:?}"
    if graphene_unpack "$graphene_tmp" 2>/dev/null; then
      mv "$graphene_tmp" "$graphene_dir" 2>/dev/null
      # Another connection got there first: mv put the folder inside it.
      rm -rf "${graphene_dir:?}/${graphene_tmp_name:?}"
    fi
    rm -rf "${graphene_tmp:?}"
    [ -f "$graphene_dir/version" ] || graphene_unsupported write "$@"
  fi
  touch "$graphene_dir/version" 2>/dev/null
  # Folders of other versions, unused for 30 days. Only names a fingerprint can start.
  for graphene_old in "${graphene_base:?}"/[0-9a-f]*; do
    [ "$graphene_old" != "$graphene_dir" ] || continue
    graphene_stamp=$graphene_old/version
    [ -f "$graphene_stamp" ] || graphene_stamp=$graphene_old
    if [ -n "$(find "$graphene_stamp" -prune -mtime +30 2>/dev/null)" ]; then
      rm -rf "${graphene_old:?}"
    fi
  done
else
  graphene_dir=$(mktemp -d "${TMPDIR:-/tmp}/graphene.XXXXXX" 2>/dev/null) ||
    graphene_unsupported write "$@"
  # Removed when the shell exits or the connection drops: sh stays its parent.
  trap 'rm -rf "${graphene_dir:?}"' EXIT
  trap 'exit 129' HUP
  trap 'exit 143' TERM
  trap : INT QUIT
  graphene_unpack "$graphene_dir" 2>/dev/null || graphene_unsupported write "$@"
fi
if [ "${graphene_subshells-}" = 0 ]; then
  : >"$graphene_dir/subshells-off"
else
  rm -f "$graphene_dir/subshells-off"
fi
umask "$graphene_umask"

. "$graphene_dir/sub/inject.sh"

graphene_signal "enter;$graphene_id;$graphene_host;$(graphene_b64 "$HOME")"
if [ "$graphene_mode" = cache ]; then
  exec "$graphene_shell" "$@"
fi
"$graphene_shell" "$@"
exit
