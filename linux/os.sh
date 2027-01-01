#!/bin/sh
# Which OS new terminals open in: this Arch, or another distro that was chosen
# in the launcher. Those are in ANYTUX_DISTROS, and the choice in a file that
# lasts as long as the desktop.
#   /usr/lib/anytux/os name|pick|terminal
here=${0%/*}; file=$XDG_RUNTIME_DIR/os
os=$(cat "$file" 2> /dev/null)
case $1 in
name) # for the status bar
    echo "${os:-Arch Linux}" ;;
terminal)
    [ -n "$os" ] || exec foot
    # Its title would be the path of wsl.exe otherwise.
    exec foot -o locked-title=yes -T "$os" "$here/in" "$os" ;;
pick)
    at=$(for name in "" $ANYTUX_DISTROS; do
        [ "$name" = "$os" ] && mark="   ✓" || mark=
        echo "${name:-Arch Linux}$mark"
    done | "$here/starter" --dmenu --index --lines $(($(echo "$ANYTUX_DISTROS" | wc -w) + 1)) --placeholder "Switch to") || exit
    set -- "" $ANYTUX_DISTROS
    [ "$at" -ge 0 ] && [ "$at" -lt $# ] || exit
    shift "$at"
    echo "$1" > "$file"
    pkill -RTMIN+8 -x waybar ;; # it asks for the name again
esac
