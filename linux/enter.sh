#!/bin/sh
# Runs in another distro, from the folder that all of them share: a program
# with its windows and sound in the desktop, or a shell. Any distro's sh has
# to understand this, however old.
here=${0%/*}; desktop=${here%/*}
export WAYLAND_DISPLAY="$desktop/wayland-1" DISPLAY="$1" PULSE_SERVER="unix:$desktop/pulse/native"
export XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=Hyprland MOZ_ENABLE_WAYLAND=1
export GDK_DISABLE=vulkan # GTK 4 would choose it, and WSL's driver for it crashes
gpu=$2; shift 2
# Only a newer Mesa can draw with Windows' driver. Others use the processor.
for driver in /usr/lib/dri /usr/lib64/dri /usr/lib/x86_64-linux-gnu/dri; do
    [ -e "$driver/d3d12_dri.so" ] || continue
    export GALLIUM_DRIVER=d3d12 LIBVA_DRIVER_NAME=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME="$gpu"
    export LD_LIBRARY_PATH="/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
    # The loader complains if the distro is too old for it.
    if [ -z "$(LD_PRELOAD="$here/for-programs.so" /bin/true 2>&1)" ]; then
        export LD_PRELOAD="$here/for-programs.so"
    fi
    break
done
[ -n "$GALLIUM_DRIVER" ] || export LIBGL_ALWAYS_SOFTWARE=1
if [ $# = 0 ]; then
    shell=$(getent passwd "$(id -u)" | cut -d: -f7)
    set -- "${shell:-/bin/sh}" -l
fi
# A bus of its own: over the distro's, a program that runs already would open
# its new window on Windows.
if command -v dbus-run-session > /dev/null 2>&1; then
    unset DBUS_SESSION_BUS_ADDRESS
    exec dbus-run-session -- "$@"
fi
exec "$@"
