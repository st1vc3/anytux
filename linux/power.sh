#!/bin/sh
# The menu of the status bar's power button. Both end the desktop with all that
# is open in it; Windows goes on. See crates/session/src/main.rs.
at=$(printf 'Restart\nShut Down\n' | "${0%/*}/starter" --dmenu --index --hide-prompt --lines 2 --width 16 \
    --anchor top-right --x-margin 8 --y-margin 6) || exit
case $at in
0) touch "$XDG_RUNTIME_DIR/restart" ;;
1) ;;
*) exit ;;
esac
kill "$ANYTUX_SESSION"
