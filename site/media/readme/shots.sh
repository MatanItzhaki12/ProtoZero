#!/bin/sh
# Draws the README's shelf pictures headless, on made-up games whose labels labels.py draws, so
# they show no one else's art: site/media/readme/shelf-*.png at the RG SP's 720x480.
# Run from anywhere on a machine that builds Proto-Zero (task run works there).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$here/../../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp -R "$here/card" "$work/card"
# each game a ROM of nothing but its header's title, as the demo card's are
rom() { # system ext size title-offset title-length name
	mkdir -p "$work/card/Games/$1"
	python3 - "$work/card/Games/$1/$6.$2" "$3" "$4" "$5" "$6" <<'PY'
import sys
path, size, at, n, name = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5]
rom = bytearray(size)
title = name.upper().encode()[:n]
rom[at:at + len(title)] = title
open(path, "wb").write(rom)
PY
}
for g in "Star Courier" "Neon Drift" "Moss & Moon" "Tide Runner" "Sky Forge" "Pixel Knight"; do
	rom GBA gba 256 160 12 "$g"
done
rom GB gb 336 308 11 "Lantern Cave"
rom GBC gbc 336 308 11 "Coral Quest"
rom SNES sfc 65536 32704 21 "Iron Comet"
mkdir -p "$work/card/Config"
printf 'gba/Neon Drift\n' > "$work/card/Config/favorites.txt"
SCREENS_CARD="$work/card" SCREENS_SCRIPT="$here/shots.script" OMEGA_CANVAS=720x480 \
	cargo run -q --release --example screens -p omega-zero -- "$work/out"
for shot in $(sed -n 's/^shot //p' "$here/shots.script"); do
	cp "$work/out/$shot.png" "$here/$shot.png"
done
