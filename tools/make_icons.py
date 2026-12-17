"""Generate application icons for the "Pixel" mark.

Small sizes (16-64 px) are drawn on the pixel grid so the LED letters stay
crisp in the tray and the taskbar. Large sizes are rendered from the same
geometry as assets/icon.svg with supersampling.

Usage: python tools/make_icons.py [preview.png]
Output: src-tauri/icons/, plus an optional preview strip of the small sizes.
"""

from __future__ import annotations

import io
import struct
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri" / "icons"

BG = (0x15, 0x11, 0x0E, 255)
OFF = (0x24, 0x1D, 0x18, 255)
ON = (0xF3, 0xE7, 0xD3, 255)

COLS, ROWS = 11, 7
# Lit LEDs of "SB" on the 11x7 board, (column, row).
LIT = {
    (1, 0), (2, 0), (3, 0), (4, 0), (6, 0), (7, 0), (8, 0), (9, 0),
    (0, 1), (6, 1), (10, 1),
    (0, 2), (6, 2), (10, 2),
    (1, 3), (2, 3), (3, 3), (6, 3), (7, 3), (8, 3), (9, 3),
    (4, 4), (6, 4), (10, 4),
    (4, 5), (6, 5), (10, 5),
    (0, 6), (1, 6), (2, 6), (3, 6), (6, 6), (7, 6), (8, 6), (9, 6),
}


def tile(size: int, radius_ratio: float = 232 / 1024) -> Image.Image:
    """Rounded dark tile with smooth corners (drawn at 8x and downscaled)."""
    k = 8
    big = Image.new("RGBA", (size * k, size * k), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle(
        (0, 0, size * k - 1, size * k - 1), radius=round(size * k * radius_ratio), fill=BG
    )
    return big.resize((size, size), Image.Resampling.LANCZOS)


def grid_icon(size: int, cell: int, gap: int, x0: int, y0: int, show_off: bool) -> Image.Image:
    """LED board snapped to whole pixels."""
    im = tile(size)
    d = ImageDraw.Draw(im)
    pitch = cell + gap
    for r in range(ROWS):
        for c in range(COLS):
            lit = (c, r) in LIT
            if not lit and not show_off:
                continue
            x, y = x0 + c * pitch, y0 + r * pitch
            d.rectangle((x, y, x + cell - 1, y + cell - 1), fill=ON if lit else OFF)
    return im


def vector_icon(size: int) -> Image.Image:
    """Same geometry as assets/icon.svg, supersampled."""
    s = 1024
    im = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((0, 0, s - 1, s - 1), radius=232, fill=BG)
    for r in range(ROWS):
        for c in range(COLS):
            x, y = 121 + c * 72, 265 + r * 72
            d.rounded_rectangle((x, y, x + 61, y + 61), radius=8, fill=ON if (c, r) in LIT else OFF)
    return im.resize((size, size), Image.Resampling.LANCZOS)


def icon(size: int) -> Image.Image:
    if size == 16:
        return grid_icon(16, 1, 0, 2, 4, False)
    if size == 24:
        return grid_icon(24, 2, 0, 1, 5, False)
    if size == 32:
        return grid_icon(32, 2, 0, 4, 8, False)
    if size == 48:
        return grid_icon(48, 3, 0, 6, 12, False)
    if size == 64:
        return grid_icon(64, 4, 1, 5, 15, True)
    return vector_icon(size)


def png_bytes(im: Image.Image) -> bytes:
    buf = io.BytesIO()
    im.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


def write_ico(path: Path, sizes: list[int]) -> None:
    """ICO with a PNG image per size, so every size keeps its own pixels."""
    blobs = [png_bytes(icon(n)) for n in sizes]
    header = struct.pack("<HHH", 0, 1, len(sizes))
    offset = 6 + 16 * len(sizes)
    entries = b""
    for n, blob in zip(sizes, blobs):
        dim = 0 if n >= 256 else n
        entries += struct.pack("<BBBBHHII", dim, dim, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
    path.write_bytes(header + entries + b"".join(blobs))


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, size in [("32x32.png", 32), ("128x128.png", 128), ("128x128@2x.png", 256), ("icon.png", 512), ("tray.png", 32)]:
        (OUT / name).write_bytes(png_bytes(icon(size)))
    write_ico(OUT / "icon.ico", [16, 24, 32, 48, 64, 256])
    if len(sys.argv) < 2:
        print("icons written to", OUT)
        return
    preview = Image.new("RGBA", (16 + 24 + 32 + 48 + 64 + 128 + 7 * 8, 136), (40, 40, 40, 255))
    x = 8
    for n in [16, 24, 32, 48, 64, 128]:
        preview.paste(icon(n), (x, 4), icon(n))
        x += n + 8
    preview.save(sys.argv[1])
    print("icons written to", OUT, "and preview to", sys.argv[1])


if __name__ == "__main__":
    main()
