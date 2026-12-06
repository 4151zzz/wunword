#!/usr/bin/env bash
# Regenerate the macOS app icons (1024 px PNGs, committed; build-app.sh packs them into .icns).
#
# Every icon sits on Apple's grid: an 824/1024 rounded square with a transparent margin, the size
# of the other apps in the Dock. The three programs' glass tiles fill 496/512 of their own SVGs
# (x=y=8, rx=108), so their viewBox is widened to 496*1024/824 around the centre. KrubOffice's
# icon is drawn on the grid already (kruboffice-macos.svg).
#
# Don't feed build-app.sh the full-bleed <app>-512.png or the web's maskable icon again: macOS
# then shows those icons too large (the apps) or as a small logo in a white square (KrubOffice).
#
# Needs resvg (brew install resvg). Run after a program's icon artwork changes:
#   packaging/macos/icons/make-mac-icons.sh
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SUITE_ROOT="$(cd "$DIR/../../../.." && pwd)"
KHIANKRUB_SRC="${KHIANKRUB_SRC:-$SUITE_ROOT/khiankrub}"
KHITKRUB_SRC="${KHITKRUB_SRC:-$SUITE_ROOT/khitkrub}"
PHUTKRUB_SRC="${PHUTKRUB_SRC:-$SUITE_ROOT/phutkrub}"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
command -v resvg >/dev/null || { echo "error: resvg not found (brew install resvg)" >&2; exit 1; }

resvg -w 1024 -h 1024 "$DIR/kruboffice-macos.svg" "$DIR/kruboffice-macos-1024.png"
for pair in "khiankrub:$KHIANKRUB_SRC" "khitkrub:$KHITKRUB_SRC" "phutkrub:$PHUTKRUB_SRC"; do
    app="${pair%%:*}" src="${pair#*:}"
    svg="$src/assets/app-icon/$app.svg"
    grep -q '<rect x="8" y="8" width="496" height="496"' "$svg" \
        || { echo "error: $svg: expected the 496 px tile at 8,8; update the viewBox below" >&2; exit 1; }
    sed 's/viewBox="0 0 512 512"/viewBox="-52.194 -52.194 616.388 616.388"/' "$svg" >"$TMP/$app.svg"
    grep -q 'viewBox="-52.194' "$TMP/$app.svg" || { echo "error: expected viewBox=\"0 0 512 512\" in $svg" >&2; exit 1; }
    resvg -w 1024 -h 1024 "$TMP/$app.svg" "$DIR/$app-macos-1024.png"
done
