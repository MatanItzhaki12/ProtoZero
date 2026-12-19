#!/usr/bin/env bash
# Draws the README's section strips with the UI kit: each an <omega-panel>'s header, active,
# 380 art pixels wide, in Night, cut out on nothing at 2x so GitHub can show it at 760x28 and
# keep it sharp on a 2x screen. Needs Google Chrome (CHROME overrides where) and Python with
# Pillow; runs on macOS, Linux and Git Bash on Windows.
#
#   strips.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
kit=$(cd "$here/../../../assets/ui" && pwd)
for c in "${CHROME:-}" "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" \
  "/c/Program Files/Google/Chrome/Application/chrome.exe" google-chrome chromium; do
  [ -n "$c" ] && command -v "$c" >/dev/null 2>&1 && { chrome=$c; break; }
done
# a file:// address Chrome reads: on Windows the path as Windows writes it
native() { if command -v cygpath >/dev/null; then cygpath -m "$1"; else echo "$1"; fi; }
url() { case "$(native "$1")" in /*) echo "file://$1" ;; *) echo "file:///$(native "$1")" ;; esac; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# file name, then the title in the strip
strips=(
  "highlights|HIGHLIGHTS"
  "added|ADDED BY PROTO-ZERO"
  "screens|SCREENS"
  "switch-local|SWITCH LOCAL"
  "supported-devices|SUPPORTED DEVICES"
  "quick-start|QUICK START"
  "controls|CONTROLS"
  "building|BUILDING"
  "credits|CREDITS"
)

# one panel to a strip, every 80 pixels down the page
panels=""
for i in "${!strips[@]}"; do
  panels+="<omega-panel label=\"${strips[$i]#*|}\" active style=\"top: $((i * 80))px\"></omega-panel>"
done
cat > "$tmp/strips.html" <<HTML
<!doctype html>
<meta charset="utf-8">
<base href="$(url "$kit")/">
<link rel="stylesheet" href="foundation/fonts.css">
<link rel="stylesheet" href="foundation/tokens.css">
<script src="foundation/pixel.js"></script>
<script src="foundation/backdrop.js"></script>
<script src="foundation/palette.js"></script>
<script src="components/omega-panel.js"></script>
<style>
  html, body { margin: 0; background: transparent; }
  omega-panel { position: absolute; left: 0; width: calc(380 * var(--u)); height: calc(30 * var(--u)); }
</style>
$panels
HTML

"$chrome" --headless=new --disable-gpu --hide-scrollbars --window-size=800,$((${#strips[@]} * 80)) \
  --force-device-scale-factor=2 --default-background-color=00000000 --virtual-time-budget=2000 \
  --allow-file-access-from-files --screenshot="$(native "$tmp/strips.png")" "$(url "$tmp/strips.html")" 2>/dev/null || true

# the panel's top edge and its 13-pixel header, 14 art pixels, 56 pixels at 2x
for i in "${!strips[@]}"; do
  out="$here/${strips[$i]%%|*}.png"
  python3 - "$tmp/strips.png" "$((i * 160))" "$out" <<'PY'
import sys
from PIL import Image
shot, top, out = sys.argv[1], int(sys.argv[2]), sys.argv[3]
Image.open(shot).crop((0, top, 1520, top + 56)).save(out, optimize=True)
PY
  echo "wrote $out"
done
