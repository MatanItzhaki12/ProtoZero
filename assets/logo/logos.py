#!/usr/bin/env python3
"""Every Proto-Zero logo, made from the one master, branding/proto-zero-logo.png.

The master is the logo on its black grid. Cut out, the logo is everything inside its white
outline: the grid is the dark run of pixels from the image's edge up to that outline, and a
sparkle's rays that reach past it are left behind with the grid.

    python3 assets/logo/logos.py            every file below, into assets/logo
    python3 assets/logo/logos.py boot STYLE W H OUT [LOGO_WIDTH]

The files, in assets/logo:

    proto-zero-logo@2x.png        840 wide, the README's, shown 420 wide so it stays sharp on a
                                  2x screen
    proto-zero-logo.png           420 wide, the site's
    proto-zero-logo-small.png     324 wide, the site's on a phone
    proto-zero-logo-bios.png      176 wide in 16 colours with no dither and its edge cut clean,
                                  the boot screen's, where an Award BIOS put its Energy Star
                                  (`task bootlogos` draws card/System's boot images with it)
    proto-zero-icon.png           64x64, the helmet alone, the site's favicon
    bootlogo-pixel-640x480.png    the logo over the shelf's grid on a 640x480 panel, as pixel
                                  art drawn 2x2; the site's link preview and the storybook's
    bootlogo-smooth-640x480.png   the same, drawn straight at the panel's pixels

`boot` draws one of the last two for any panel, OUT a png or the 24-bit bmp a bootloader
draws (`task bootlogos:logo`). Needs Pillow.
"""

import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

HERE = Path(__file__).resolve().parent
MASTER = HERE.parent.parent / "branding" / "proto-zero-logo.png"

# Brighter than this is the white outline the flood from the edge stops at; the grid's lines
# and the JPEG's noise round them stay well under it.
OUTLINE = 170

# The helmet's dome in the master, above the banner: its crest and circuits, rimmed in blue and
# white, for the icon. Lower down the banner's letters cross it, which at 64 pixels only blur.
HELMET = (980, 120, 1520, 548)

# The shelf's grid, as the frontend draws it: a line every 20 art pixels.
GRID_BG = (5, 5, 8)
GRID_LINE = (28, 28, 30)

# How wide the boot logo stands on a 640x480 panel, as the old one did.
BOOT_WIDTH = 414


def cutout(master: Image.Image) -> tuple[Image.Image, tuple[int, int, int, int]]:
    """The logo with everything outside its white outline see-through, cut to the outline, and
    where that cut stands in the master."""
    rgb = master.convert("RGB")
    w, h = rgb.size
    bright = rgb.convert("L").point(lambda v: 255 if v >= OUTLINE else 0)
    # a dark frame round it, so one flood from a corner reaches the whole edge
    walls = Image.new("L", (w + 2, h + 2), 0)
    walls.paste(bright, (1, 1))
    ImageDraw.floodfill(walls, (0, 0), 128)
    # everything the flood did not reach is the logo, but for bright specks outside the
    # outline: keep only what joins the outline, flooded from its topmost pixel
    inside = walls.point(lambda v: 0 if v == 128 else 255)
    left, top, right, _ = inside.getbbox()
    x = next(x for x in range(left, right) if inside.getpixel((x, top)) == 255)
    ImageDraw.floodfill(inside, (x, top), 200)
    mask = inside.point(lambda v: 255 if v == 200 else 0).crop((1, 1, w + 1, h + 1))
    # half a pixel of softness, so the cut edge downsizes smooth
    mask = mask.filter(ImageFilter.GaussianBlur(0.6))
    logo = rgb.convert("RGBA")
    logo.putalpha(mask)
    box = mask.getbbox()
    return logo.crop(box), box


def sized(logo: Image.Image, width: int) -> Image.Image:
    """`logo` `width` pixels wide, its aspect kept."""
    height = round(logo.height * width / logo.width)
    return logo.resize((width, height), Image.Resampling.LANCZOS, reducing_gap=3.0)


def save(im: Image.Image, path: Path) -> None:
    if path.suffix == ".bmp":
        im.convert("RGB").save(path, "BMP")
    else:
        im.save(path, optimize=True)
    print(f"wrote {path} ({im.width}x{im.height})")


def bios(logo: Image.Image) -> Image.Image:
    """176 wide, as a BIOS's VGA logo was drawn: 16 colours, no dither, a clean edge."""
    small = sized(logo, 176)
    opaque = small.getchannel("A").point(lambda v: 255 if v >= 128 else 0)
    flat = Image.new("RGB", small.size, (0, 0, 0))
    flat.paste(small.convert("RGB"), mask=opaque)
    # the palette from the logo's own pixels only, so the black around it takes no colour
    rgb, alpha = flat.tobytes(), opaque.tobytes()
    pixels = b"".join(rgb[3 * i : 3 * i + 3] for i, a in enumerate(alpha) if a)
    palette = Image.frombytes("RGB", (len(pixels) // 3, 1), pixels)
    palette = palette.quantize(16, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    out = flat.quantize(palette=palette, dither=Image.Dither.NONE).convert("RGBA")
    out.putalpha(opaque)
    return out


def icon(master: Image.Image, logo_box: tuple[int, int, int, int], logo: Image.Image) -> Image.Image:
    """The helmet's dome, 64x64: the cut-out logo's pixels inside HELMET, in the middle of a
    see-through square."""
    full = Image.new("RGBA", master.size, (0, 0, 0, 0))
    full.paste(logo, logo_box[:2])
    dome = full.crop(HELMET)
    side = max(dome.size)
    square = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    square.paste(dome, ((side - dome.width) // 2, (side - dome.height) // 2))
    return square.resize((64, 64), Image.Resampling.LANCZOS, reducing_gap=3.0)


def grid(w: int, h: int, step: int) -> Image.Image:
    im = Image.new("RGB", (w, h), GRID_BG)
    d = ImageDraw.Draw(im)
    for x in range(0, w, step):
        d.line([(x, 0), (x, h - 1)], fill=GRID_LINE)
    for y in range(0, h, step):
        d.line([(0, y), (w - 1, y)], fill=GRID_LINE)
    return im


def boot(logo: Image.Image, style: str, w: int, h: int, width: int) -> Image.Image:
    """The logo `width` wide in the middle of a `w` x `h` panel, over the shelf's grid."""
    if style == "smooth":
        screen = grid(w, h, 40)
        mark = sized(logo, width)
        screen.paste(mark, ((w - mark.width) // 2, (h - mark.height) // 2), mark)
        return screen
    if style == "pixel":
        # art pixels at half size, each drawn 2x2, the edge cut clean
        lw, lh = w // 2, h // 2
        screen = grid(lw, lh, 20)
        mark = sized(logo, width // 2)
        mark.putalpha(mark.getchannel("A").point(lambda v: 255 if v >= 128 else 0))
        screen.paste(mark, ((lw - mark.width) // 2, (lh - mark.height) // 2), mark)
        return screen.resize((w, h), Image.Resampling.NEAREST)
    sys.exit(f"logos.py: STYLE is pixel or smooth, not {style}")


def main() -> None:
    master = Image.open(MASTER)
    logo, box = cutout(master)
    args = sys.argv[1:]
    if args and args[0] == "boot":
        style, w, h, out = args[1], int(args[2]), int(args[3]), Path(args[4])
        width = int(args[5]) if len(args) > 5 else BOOT_WIDTH
        save(boot(logo, style, w, h, width), out)
        return
    if args:
        sys.exit(__doc__)
    save(sized(logo, 840), HERE / "proto-zero-logo@2x.png")
    save(sized(logo, 420), HERE / "proto-zero-logo.png")
    save(sized(logo, 324), HERE / "proto-zero-logo-small.png")
    save(bios(logo), HERE / "proto-zero-logo-bios.png")
    save(icon(master, box, logo), HERE / "proto-zero-icon.png")
    save(boot(logo, "pixel", 640, 480, BOOT_WIDTH), HERE / "bootlogo-pixel-640x480.png")
    save(boot(logo, "smooth", 640, 480, BOOT_WIDTH), HERE / "bootlogo-smooth-640x480.png")


if __name__ == "__main__":
    main()
