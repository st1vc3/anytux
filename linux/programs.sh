#!/bin/sh
# Prints what another distro's programs say about themselves, for the desktop's
# list of programs. Then keeps the distro running until its input closes.
# WSL keeps the clock that all distros share at Windows' time. If that is wrong,
# a distro that sets internet time makes the two pull against each other, and the
# clock runs up to a tenth too fast or slow, which can be heard. So the distro's
# own time service is off until the distro stops. It may have set the clock once
# before this, which WSL takes up to a minute to put right.
if command -v systemctl > /dev/null 2>&1; then
    systemctl mask --runtime --now systemd-timesyncd chrony chronyd ntp ntpd ntpsec > /dev/null 2>&1
fi
for file in /usr/share/applications/*.desktop /usr/local/share/applications/*.desktop \
    /var/lib/snapd/desktop/applications/*.desktop /var/lib/flatpak/exports/share/applications/*.desktop; do
    [ -f "$file" ] || continue
    echo "@file ${file##*/}"
    cat "$file"
    echo
done
echo "@end"
# When it is through with the graphics device; see guests.rs.
if command -v systemctl; then timeout 30 systemctl is-system-running --wait; fi > /dev/null 2>&1
if command -v udevadm; then udevadm settle --timeout=10; fi > /dev/null 2>&1
echo "@started"
cat > /dev/null
