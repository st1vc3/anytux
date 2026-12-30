#!/bin/bash
# For video-seen-test.ps1. The stream has no clock, so this looks at the part
# in which pictures were sent while the video was in full view: the last third
# before Firefox closed. Prints how many differ from the one before.
#   video-seen.sh <name>    looks at <name>.hevc and writes <name>.png
cd "$(dirname "$0")" || exit
NAME=$1
grep -hE '^\[.*(4K:|\.mp4|\.webm|v1080|seen|decoders|FAILED)' ~/.local/share/winarny/logs/run.log |
    sed -E 's/"(callbacks|error|codec|buffered_s)": [^,}]*,? ?//g' | cut -c1-260

PICTURES=$(ffprobe -v error -count_packets -show_entries stream=nb_read_packets -of csv=p=0 "$NAME.hevc")
FIRST=$((PICTURES * 55 / 100)) LAST=$((PICTURES * 75 / 100))

look() { # look <filter> <output options...>: at the pictures from FIRST to LAST
    ffmpeg -hide_banner -loglevel fatal -y -i "$NAME.hevc" -vf "select='between(n,$FIRST,$LAST)$1" -fps_mode passthrough "${@:2}"
}
look "',scale=96:54:flags=area,format=gray" -f rawvideo - | python3 video-seen.py
# Twelve of them in one picture, to look at.
look "*not(mod(n,$(((LAST - FIRST) / 12 + 1))))',scale=480:-1,tile=4x3" -frames:v 1 "$NAME.png"
