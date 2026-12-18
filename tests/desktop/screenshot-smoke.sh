#!/usr/bin/env bash
# Smoke test for packages/mote-session/mote-screenshot.
# Runs only where a Wayland session with grim/slurp/wl-clipboard exists (Mote D1/D4, or a nested labwc).
# It never touches the real Pictures dir: XDG_PICTURES_DIR is a temp dir.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
script="$here/packages/mote-session/mote-screenshot"

for tool in grim slurp wl-copy wl-paste; do
    command -v "$tool" >/dev/null || { echo "SKIP: $tool is not installed" >&2; exit 0; }
done
[[ -n ${WAYLAND_DISPLAY:-} ]] || { echo "SKIP: no WAYLAND_DISPLAY" >&2; exit 0; }

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export XDG_PICTURES_DIR="$work/pics"

# 1. full screen: writes a PNG, prints its path, and puts image/png on the clipboard.
file=$("$script" full)
[[ -f $file ]] || { echo "FAIL: full did not write $file" >&2; exit 1; }
[[ $(head -c 8 "$file" | od -An -tx1 | tr -d ' \n') == 89504e470d0a1a0a ]] || { echo "FAIL: not a PNG" >&2; exit 1; }
[[ $(wl-paste --list-types) == *image/png* ]] || { echo "FAIL: clipboard has no image/png" >&2; exit 1; }

# 2. region with an explicit geometry, so no interactive slurp is needed.
file=$("$script" region "0,0 320x200")
[[ -f $file ]] || { echo "FAIL: region did not write $file" >&2; exit 1; }
python3 - "$file" <<'PY'
import struct, sys
d = open(sys.argv[1], 'rb').read(33)
w, h = struct.unpack('>II', d[16:24])
assert (w, h) == (320, 200), (w, h)
PY

# 3. bad usage exits 2.
set +e
"$script" nonsense >/dev/null 2>&1
rc=$?
set -e
[[ $rc -eq 2 ]] || { echo "FAIL: bad usage exited $rc" >&2; exit 1; }

echo 'OK: mote-screenshot full/region/usage'
