# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow==12.3.0", "resvg-py==0.5.0"]
# ///
"""Regenerate the app icons with `uv run scripts/render-brand-icons.py`."""
from io import BytesIO
from pathlib import Path
from xml.etree import ElementTree as ET

from PIL import Image, ImageFilter
import resvg_py

DESKTOP = Path(__file__).resolve().parents[1] / 'projects' / 'clients' / 'desktop' / 'assets'


def crystal(size):
    root = ET.parse(DESKTOP / 'crystal.svg').getroot()
    png = resvg_py.svg_to_bytes(svg_string=ET.tostring(root, encoding='unicode'), width=size, height=size)
    return Image.open(BytesIO(png)).convert('RGBA')


def main():
    tile = crystal(1024)
    tile.save(DESKTOP / 'icon.png')
    icon = tile.resize((192, 192), Image.Resampling.LANCZOS)
    icon.save(DESKTOP / 'window-icon.png')
    icon.save(DESKTOP / 'mark.png')  # The mark used by the README and project site.

    # Center the tile on the canvas. The shadow sits eight pixels lower, independent of the gem.
    mac_tile = tile.resize((842, 842), Image.Resampling.LANCZOS)
    inset = (tile.width - mac_tile.width) // 2
    alpha = Image.new('L', tile.size)
    alpha.paste(mac_tile.getchannel('A'), (inset, inset + 8))
    shadow = Image.new('RGBA', tile.size)
    shadow.putalpha(alpha.filter(ImageFilter.GaussianBlur(13)).point(lambda p: round(p * .22)))
    shadow.alpha_composite(mac_tile, (inset, inset))
    shadow.save(DESKTOP / 'icon-mac.png')


if __name__ == '__main__':
    main()
