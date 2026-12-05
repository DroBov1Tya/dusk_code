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

CLIENTS = Path(__file__).resolve().parents[1] / 'projects' / 'clients'
DESKTOP = CLIENTS / 'desktop' / 'assets'
WEB = CLIENTS / 'freehand' / 'web'
BROWSER = CLIENTS / 'browser' / 'assets'


def crystal(source, size, small=False):
    root = ET.fromstring(source.read_bytes())
    if small:  # Give the gem a little more room in a 16px browser tab.
        root.find(".//*[@id='crystal']").set('transform', 'translate(128 128) scale(1.10) translate(-128 -128)')
    png = resvg_py.svg_to_bytes(svg_string=ET.tostring(root, encoding='unicode'), width=size, height=size)
    return Image.open(BytesIO(png)).convert('RGBA')


def main():
    tile = crystal(DESKTOP / 'crystal.svg', 1024)
    tile.save(DESKTOP / 'icon.png')
    tile.resize((192, 192), Image.Resampling.LANCZOS).save(DESKTOP / 'window-icon.png')
    for size, name in [(16,'favicon-16.png'), (32,'favicon-32.png'), (180,'apple-touch-icon.png'), (192,'dusk-mark.png')]:
        browser_tile = crystal(WEB / 'dusk-crystal.svg', 1024, small=size <= 32)
        icon = browser_tile.resize((size, size), Image.Resampling.LANCZOS)
        icon.save(WEB / name)
        if size == 192:
            icon.save(DESKTOP / 'mark.png')  # The mark used by the README and project site.
        else:
            icon.save(BROWSER / name)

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
