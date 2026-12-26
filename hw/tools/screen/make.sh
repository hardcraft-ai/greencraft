#!/bin/sh
# SPDX-License-Identifier: Apache-2.0
# demo.html drawn by a browser (CHROME) into demo.pbm, 200 x 200 dots. Uses macOS's sips.
cd "$(dirname "$0")" || exit 1; T=$(mktemp -d)
perl -e 'alarm shift; exec @ARGV' 40 "${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}" --headless --disable-gpu --hide-scrollbars \
  --force-device-scale-factor=1 --window-size=200,200 --screenshot="$T/d.png" "file://$PWD/demo.html" >/dev/null 2>&1
sips -s format bmp "$T/d.png" --out "$T/d.bmp" >/dev/null
python3 - "$T/d.bmp" <<'P'
import struct, sys
b = open(sys.argv[1], "rb").read()
off, = struct.unpack("<I", b[10:14]); w, h = struct.unpack("<ii", b[18:26]); n = struct.unpack("<H", b[28:30])[0] // 8
s = (w * n + 3) // 4 * 4
rows = []
for y in range(200):
    r = off + (y if h < 0 else h - 1 - y) * s
    rows.append("".join("1" if sum(b[r + x * n:r + x * n + 3]) < 384 else "0" for x in range(200)))
open("demo.pbm", "w").write("P1\n# GreenCraft: a drawn example of the display\n200 200\n" + "\n".join(rows) + "\n")
P
rm -r "$T"
