# Graphene Term: sourced by `sh` to set up the start of the shell graphene_name (zsh,
# bash or fish) with the scripts of graphene_dir and the token graphene_token, as a
# login shell when graphene_login is 1. The injection of
# src/timeline/shell_integration.rs. The flags it needs are put before the positional
# parameters.

GRAPHENE_BLOCK_TOKEN=$graphene_token
GRAPHENE_INTEGRATION_DIR=$graphene_dir
export GRAPHENE_BLOCK_TOKEN GRAPHENE_INTEGRATION_DIR
case $graphene_name in
  zsh)
    if [ -n "${ZDOTDIR+set}" ]; then
      GRAPHENE_ZDOTDIR=$ZDOTDIR
      export GRAPHENE_ZDOTDIR
    fi
    ZDOTDIR=$graphene_dir/zsh
    export ZDOTDIR
    [ "$graphene_login" != 1 ] || set -- -l "$@"
    ;;
  bash)
    # A login bash ignores --rcfile: the script reads the login files itself.
    if [ "$graphene_login" = 1 ]; then
      GRAPHENE_BASH_LOGIN=1
      export GRAPHENE_BASH_LOGIN
      set -- --rcfile "$graphene_dir/bash/graphene.bash" "$@"
    else
      if [ -n "${ENV+set}" ]; then
        GRAPHENE_BASH_ENV=$ENV
        export GRAPHENE_BASH_ENV
      fi
      ENV=$graphene_dir/bash/graphene.bash
      export ENV
      set -- --posix "$@"
    fi
    ;;
  fish)
    if [ -n "${XDG_DATA_DIRS+set}" ]; then
      GRAPHENE_XDG_DATA_DIRS=$XDG_DATA_DIRS
      export GRAPHENE_XDG_DATA_DIRS
    fi
    XDG_DATA_DIRS=$graphene_dir:${XDG_DATA_DIRS:-/usr/local/share:/usr/share}
    export XDG_DATA_DIRS
    [ "$graphene_login" != 1 ] || set -- -l "$@"
    ;;
esac
