#!/usr/bin/env python3
"""The icon Steam shows for Arena, as an .ico with the larger sizes it doesn't have: for the releases, never for the repository.

    steam-icon.py INTO.ico

Steam's own is of 32, 24, 20 and 16 pixels, and those are kept as they are. It was cut out of the painting behind the game's page
in Steam's library, the sky in it painted red: the sizes of 48 to 256 are made from that painting the same way. Both are
downloaded from Steam's servers (shared.akamai.steamstatic.com). Needs ImageMagick and numpy.
"""
import io
import struct
import subprocess
import sys
import urllib.request

import numpy as np

FROM = "https://shared.akamai.steamstatic.com/"
ICON = FROM + "community_assets/images/apps/1812290/b2a62ddf6f37a531fb6e1f249f1f2cc3680c75ec.ico"
PAINTING = FROM + "store_item_assets/steam/apps/1812290/library_hero.jpg"
# Where in the painting the icon is: 12 levels of 255 away from Steam's own in its 760 pixels that aren't sky.
CROP = "216x216+1147+37"
N = 256
LIGHT = np.array([0.3, 0.59, 0.11])


def get(url):
    with urllib.request.urlopen(url, timeout=60) as answer:
        return answer.read()


def convert(data, *arguments):
    return subprocess.run(["convert", *arguments], input=data, stdout=subprocess.PIPE, check=True).stdout


def pixels(raw, size):
    return np.frombuffer(raw, np.uint8).reshape(size, size, 3).astype(float)


def blur(a, r):
    k, p = np.ones(2 * r + 1) / (2 * r + 1), np.pad(a, r, mode="edge")
    for axis in (0, 1):
        p = np.apply_along_axis(lambda line: np.convolve(line, k, "valid"), axis, p)
    return p


def painted(steam, painting):
    """The painting's part, its sky as red as Steam's: by how light each place near the sky is, next to the sky there."""
    red = steam[0, 0]
    sky_of_steam = (np.abs(steam - red).sum(2) < 45).astype(float)
    near = blur(np.kron(sky_of_steam, np.ones((N // 32, N // 32))), 9)  # 1 in the sky, 0 in the figure
    light = painting @ LIGHT
    sky = ((near > 0.5) & (light > 190)).astype(float)
    around, known = np.ones((N, N)) * 255, np.zeros((N, N), bool)
    for r in (6, 16, 48, 90):
        share = blur(sky, r)
        take = ~known & (share > 0.02)
        around[take] = (blur(light * sky, r) / np.maximum(share, 1e-9))[take]
        known |= take
    covers = np.clip((np.clip(light / around * 1.06, 0, 1) - 0.45) / 0.5, 0, 1)[..., None]
    edge = np.minimum(painting, (light * 1.1)[..., None]) * (1 - covers) + red * covers
    part = np.clip((near - 0.08) / 0.5, 0, 1)
    part = np.clip(part * part * (3 - 2 * part) * 1.6, 0, 1)[..., None]
    out = painting * (1 - part) + edge * part
    return np.where((near > 0.97)[..., None], red, out).clip(0, 255).round().astype(np.uint8)


def bitmap(rgb, size):
    """A picture as an icon holds it: BGRA from the bottom up, then a mask of one bit a pixel, none of it cut out."""
    a = np.frombuffer(rgb, np.uint8).reshape(size, size, 3)[::-1, :, ::-1]
    bgra = np.dstack([a, np.full((size, size), 255, np.uint8)]).tobytes()
    mask = bytes((size + 31) // 32 * 4 * size)
    return struct.pack("<3I2H6I", 40, size, size * 2, 1, 32, 0, len(bgra) + len(mask), 0, 0, 0, 0) + bgra + mask


def main(into):
    icon = get(ICON)
    _, _, count = struct.unpack_from("<3H", icon)
    pictures = []
    for n in range(count):
        width, _, _, _, _, _, length, at = struct.unpack_from("<4B2H2I", icon, 6 + 16 * n)
        pictures.append((width, icon[at : at + length]))
    steam = pixels(convert(icon, "ICO:-[0]", "-depth", "8", "RGB:-"), 32)
    cut = ["-crop", CROP, "+repage", "-filter", "Lanczos", "-resize", f"{N}x{N}!", "-depth", "8", "RGB:-"]
    large = painted(steam, pixels(convert(get(PAINTING), "JPG:-", *cut), N)).tobytes()
    given = ["-size", f"{N}x{N}", "-depth", "8", "RGB:-"]
    pictures.append((N, convert(large, *given, "PNG24:-")))
    for size in (128, 64, 48):
        small = convert(large, *given, "-filter", "Lanczos", "-resize", f"{size}x{size}", "-depth", "8", "RGB:-")
        pictures.append((size, bitmap(small, size)))
    pictures.sort(key=lambda picture: -picture[0])
    out, at = io.BytesIO(), 6 + 16 * len(pictures)
    out.write(struct.pack("<3H", 0, 1, len(pictures)))
    for size, data in pictures:
        out.write(struct.pack("<4B2H2I", size % 256, size % 256, 0, 0, 1, 32, len(data), at))
        at += len(data)
    for _, data in pictures:
        out.write(data)
    with open(into, "wb") as file:
        file.write(out.getvalue())


main(sys.argv[1])
