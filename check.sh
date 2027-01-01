#!/bin/sh
# Builds everything into anytux.exe, runs the tests and lints:
#   wsl -d anytux-arch sh ./check.sh
. ./env.sh
O=$(mktemp -d); WIN="env CARGO_TARGET_DIR=$ANYTUX_HOME/target-win ANYTUX_FILES_FROM=$ANYTUX_HOME/linux.tar.gz"
T="--target x86_64-pc-windows-gnu"; B=$CARGO_TARGET_DIR/release
pack() { # the Linux programs, as they will be in /usr/lib/anytux
    P=$O/pack; mkdir "$P" &&
        cp "$B/anytux-session" "$B/anytux-agent" "$B/anytux-video" linux/hyprland.lua linux/waybar.jsonc linux/waybar.css linux/fuzzel.ini linux/wallpaper.jpg "$P" &&
        cp linux/in.sh "$P/in" && cp linux/enter.sh "$P/enter" && cp linux/programs.sh "$P/programs" &&
        cp linux/os.sh "$P/os" && cp linux/power.sh "$P/power" && cp linux/starter.sh "$P/starter" &&
        cp "$B/libanytux_drv_video.so" "$P/anytux_drv_video.so" &&
        cp "$B/libanytux_for_hyprland.so" "$P/for-hyprland.so" &&
        cp "$B/libanytux_for_programs.so" "$P/for-programs.so" &&
        strip "$P"/anytux-* "$P"/*.so && chmod 755 "$P"/* && chmod 644 "$P/hyprland.lua" "$P"/waybar.* "$P/fuzzel.ini" "$P/wallpaper.jpg" &&
        tar -c --sort=name --mtime=@0 --owner=0 --group=0 -C "$P" . | gzip -9n > "$ANYTUX_HOME/linux.tar.gz"
}
cargo fmt --all
python3 crates/launcher/notices.py || exit # THIRD-PARTY.txt, which goes into anytux.exe
LINUX="-p anytux-agent -p anytux-session -p anytux-video -p anytux-driver -p anytux-for-hyprland -p anytux-for-programs"
{ cargo build --release $LINUX && pack; echo "exit $?"; } > "$O/0-linux" 2>&1
{ cargo test --workspace; echo "exit $?"; } > "$O/1-tests" 2>&1 &
{ CARGO_TARGET_DIR=$ANYTUX_HOME/target-lint cargo clippy --workspace --all-targets -- -D warnings; echo "exit $?"; } > "$O/2-lint-linux" 2>&1 &
# The launcher's own tests are Windows programs, which WSL can run from there.
{ $WIN cargo build --release -p anytux-host -p anytux-launcher $T && $WIN cargo clippy -p anytux-host -p anytux-launcher --all-targets $T -- -D warnings &&
    $WIN cargo test --no-run -p anytux-launcher $T 2>&1 | tee "$O/tests" && cp "$(sed -n "s/.*Executable.*(\(.*\))/\1/p" "$O/tests")" bin/launcher-tests.exe; echo "exit $?"; } > "$O/3-windows" 2>&1 &
wait
bad=0
for f in "$O"/?-*; do
    echo "== ${f##*/}"
    if [ "$(tail -1 "$f")" = "exit 0" ]; then grep -E '^test |^exit' "$f" | grep -v ' 0 passed'; else cat "$f"; bad=1; fi
done
cp "$ANYTUX_HOME/target-win/x86_64-pc-windows-gnu/release/anytux.exe" . || { echo "anytux.exe was not replaced"; bad=1; }
{ cat anytux.exe && gzip -dc "$ANYTUX_HOME/linux.tar.gz"; } | grep -aqF "$HOME/" && { echo "anytux.exe has paths of $HOME in it"; bad=1; }
rm -r "$O"
exit $bad
