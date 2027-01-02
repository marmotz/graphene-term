# Graphene Term: shared by the wrappers which open a shell inside an integrated one
# (sub/graphene-shell, ssh/graphene-ssh). Sourced by `sh`, with graphene_root set to the
# folder of the integration scripts.
#
# A wrapper calls graphene_wanted before anything, then graphene_session,
# graphene_draw, graphene_announce, runs the shell and calls graphene_leave. A shell
# which can read graphene_root is started with sub/inject.sh; one reached as another
# user or in a container runs `sh -c "$(graphene_script <shell> <login>)"`.

# The files a shell needs on the other side of `sh -c`.
graphene_files='zsh/.zshenv bash/graphene.bash fish/vendor_conf.d/graphene.fish
ssh/graphene-ssh ssh/bootstrap.sh sub/common.sh sub/inject.sh sub/graphene-shell version'

# Whether a wrapper may act: on a terminal, with the setting on (Graphene writes the
# file `subshells-off` when it is not).
graphene_wanted() {
  [ -t 0 ] && [ -t 1 ] && [ ! -e "$graphene_root/subshells-off" ] &&
    command -v base64 >/dev/null 2>&1
}

# Takes the token of the calling shell out of the environment.
graphene_session() {
  graphene_parent=${GRAPHENE_BLOCK_TOKEN-}
  unset GRAPHENE_BLOCK_TOKEN GRAPHENE_INTEGRATION_DIR
}

# The number which pairs `enter` with `leave`, and the token of the new shell. Fails
# without the token of the calling shell or a random one: no integration then.
graphene_draw() {
  [ -n "$graphene_parent" ] || return 1
  graphene_id=$(od -An -N4 -tu4 /dev/urandom 2>/dev/null | tr -d ' \n')
  [ -n "$graphene_id" ] || graphene_id=$$
  graphene_connection=$(od -An -N16 -tx1 /dev/urandom 2>/dev/null | tr -d ' \n')
  [ ${#graphene_connection} -eq 32 ]
}

graphene_b64() {
  printf '%s' "$1" | base64 | tr -d '\r\n'
}

# Announces the shell about to start: $1 is `local` (same machine, paths can be opened)
# or `container`, $2 its name.
graphene_announce() {
  printf '\033]6973;%s;shell-mode;%s;%s;%s;%s\033\\' "$graphene_parent" "$graphene_id" \
    "$1" "$(graphene_b64 "$2")" "$graphene_connection"
}

# The shell ended with status $1.
graphene_leave() {
  printf '\033]6973;%s;leave;%s;%s\033\\' "$graphene_parent" "$graphene_id" "$1"
}

graphene_encode() {
  base64 <"$1" | tr -d '\r\n'
}

# Sets graphene_package, one "<path> <content in base64>" entry per file, on one line:
# a command line sent to a host cannot hold a newline.
graphene_pack() {
  graphene_package=
  for graphene_file in $graphene_files; do
    graphene_data=$(graphene_encode "$graphene_root/$graphene_file")
    [ -n "$graphene_data" ] || return 1
    graphene_package="$graphene_package$graphene_file $graphene_data;"
  done
}

# The script for `sh -c` which writes the integration on the other side and starts the
# shell $1 with it (empty: $SHELL there), as a login shell when $2 is 1. The positional
# parameters of that `sh` are given to the shell. A failure starts the plain shell.
graphene_script() {
  graphene_pack || return 1
  graphene_bootstrap=$(graphene_encode "$graphene_root/ssh/bootstrap.sh")
  graphene_plain_flag=
  [ "$2" != 1 ] || graphene_plain_flag=' -l'
  printf '%s' "graphene_token=$graphene_connection; graphene_id=$graphene_id; \
graphene_mode=ephemeral; graphene_quiet=1; graphene_shell='$1'; graphene_login=$2; \
graphene_host=$(graphene_b64 shell); graphene_package=\"$graphene_package\"; \
graphene_b64d=-d; [ \"\$(echo Zw== | base64 -d 2>/dev/null)\" = g ] || graphene_b64d=-D; \
if [ \"\$(echo Zw== | base64 \$graphene_b64d 2>/dev/null)\" = g ]; \
then eval \"\$(echo $graphene_bootstrap | base64 \$graphene_b64d)\"; \
else exec \"\${graphene_shell:-\$SHELL}\"$graphene_plain_flag \"\$@\"; fi"
}
