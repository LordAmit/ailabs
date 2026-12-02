"""Turn the web app's WOFF2 fonts (../fonts) into the static TTF files the desktop app embeds
(fonts/). egui reads TrueType but not WOFF2, and draws a variable font at its default weight
only, so each weight the app uses becomes its own file.

Needs fontTools and brotli: `make fonts` sets them up in target/fontvenv and runs this.
"""
import os
import sys

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

SRC = os.path.join(os.path.dirname(__file__), "..", "..", "fonts")
OUT = os.path.join(os.path.dirname(__file__), "..", "fonts")

# (web font, weight or None for a static font, output name)
JOBS = [
    ("inter-400-600.woff2", 400, "Inter-Regular.ttf"),
    ("inter-400-600.woff2", 600, "Inter-SemiBold.ttf"),
    ("archivo-500-700.woff2", 600, "Archivo-SemiBold.ttf"),
    ("archivo-500-700.woff2", 700, "Archivo-Bold.ttf"),
    ("geist-mono-400-500.woff2", 400, "GeistMono-Regular.ttf"),
    ("geist-mono-400-500.woff2", 500, "GeistMono-Medium.ttf"),
    ("instrument-serif-italic.woff2", None, "InstrumentSerif-Italic.ttf"),
]


def main():
    os.makedirs(OUT, exist_ok=True)
    for src, weight, out in JOBS:
        font = TTFont(os.path.join(SRC, src))
        if weight is not None:
            font = instantiateVariableFont(font, {"wght": weight})
        font.flavor = None
        font.save(os.path.join(OUT, out))
        print("wrote", out)


if __name__ == "__main__":
    sys.exit(main())
