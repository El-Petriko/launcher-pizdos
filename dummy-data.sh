#!/bin/sh
# Fills the config/state dirs with fake games (+covers, playtime, favorites) to test the UI.
# Exes don't exist, so "run" fails on purpose. Remove: rm ~/.config/launcher-pizdos/games/dummy-*.toml
set -e
C=${LPZ_CONFIG_DIR:-$HOME/.config/launcher-pizdos}
S=${LPZ_STATE_DIR:-$HOME/.local/state/launcher-pizdos}
mkdir -p "$C/games" "$C/covers" "$S"
now=$(date +%s)
# rerun-safe: append state only once (duplicate TOML tables would break state.toml)
grep -qs '^\[dummy-' "$S/state.toml" && skip=1 || skip=0
i=0
for g in "Cyber Drift:#ff3b6b" "Iron Lantern:#f2a33a" "Moss Kingdom:#3ec46d" "Neon Tide:#3aa0ff" \
         "Hollow Signal:#9b6bff" "Rust Prairie:#c4623e" "Frost Engine:#7fe0f0" "Paper Wolves:#e0d86b"; do
  name=${g%%:*} col=${g##*:} slug=dummy-$(echo "$name" | tr 'A-Z ' 'a-z-')
  cat > "$C/games/$slug.toml" <<EOF
name = "$name"
exe = "/nonexistent/$slug/game.exe"
prefix = "/nonexistent/$slug/prefix"
proton = "GE-Proton"
EOF
  magick -size 600x900 "gradient:$col-#0c1016" -gravity center -fill white -pointsize 64 \
    -annotate 0 "$(echo "$name" | tr ' ' '\n')" "$C/covers/$slug.png"
  i=$((i + 1))
  # every game but the last two gets playtime; odd ones are favorites
  [ $i -gt 6 ] || [ $skip = 1 ] && continue
  fav=$([ $((i % 2)) -eq 1 ] && echo "favorite = true" || true)
  cat >> "$S/state.toml" <<EOF
[$slug]
playtime_secs = $((i * 5400 + 600))
last_played = $((now - i * 86400))
$fav
sessions = [[$((now - i * 86400 - 3600)), 3600], [$((now - i * 172800)), $((i * 1800))]]

EOF
done
echo "ok: $i jocuri dummy în $C"
