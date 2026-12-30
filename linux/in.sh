#!/bin/sh
# Runs a program of another WSL distro in this desktop, or a shell there:
#   /usr/lib/anytux/in DISTRO [PROGRAM...]
# ANYTUX_WSL is Windows' wsl.exe. What the distro does then is in enter.sh.
distro=$1; shift
cd "${ANYTUX_WSL%/*}" || exit # it complains about folders that only Linux has
name=$("$ANYTUX_WSL" -d "$distro" -u root --exec getent passwd 1000 < /dev/null | tr -d '\r' | cut -d: -f1)
if [ -z "$name" ]; then
    echo "$distro has no user with the number 1000, whom the desktop belongs to." >&2
    [ ! -t 0 ] || sleep 10 # or the terminal is gone before it can be read
    exit 1
fi
exec "$ANYTUX_WSL" -d "$distro" -u "$name" --cd "~" --exec /bin/sh "$XDG_RUNTIME_DIR/guest/enter" "$DISPLAY" "$MESA_D3D12_DEFAULT_ADAPTER_NAME" "$@"
