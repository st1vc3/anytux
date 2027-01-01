#!/bin/sh
# The program starter, with your own settings if there are any.
[ -e "${XDG_CONFIG_HOME:-$HOME/.config}/fuzzel/fuzzel.ini" ] && exec fuzzel "$@"
exec fuzzel --config /usr/lib/anytux/fuzzel.ini "$@"
