#!/usr/bin/env python3
"""Mockup of Settings > Rust clients, drawn from the app's own metrics.

Colours come from packages/oneclient_app/assets/themes/dark.json (PolyGlass
Dark, the default palette); sizes come from the code: the settings shell's
paddings and 225/33 sidebar rows, search_width_for(), settings_row's radii, the
button and text-input size layouts, and the layout values written in
view/app/settings/rust_clients.rs.
"""

import json
import re
from PIL import Image, ImageDraw, ImageFont

ROOT = "/home/user/OneLauncher-cooked-it-flat"
OUT = f"{ROOT}/ui-preview/rust-clients-dark-" + (__import__("sys").argv[1] if len(__import__("sys").argv) > 1 else "available") + ".png"
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"
FONT_B = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"

W, H = 1200, 800
SS = 2

theme = json.load(open(f"{ROOT}/packages/oneclient_app/assets/themes/dark.json"))["colors"]
PAGE, ELEVATED, CARD = theme["page"], theme["page_elevated"], theme["card"]
BORDER, TEXT, TEXT2, BRAND = theme["border"], theme["text"], theme["text_secondary"], theme["accent"]
SUCCESS = "#239A60"
DANGER = "#FF4444"
GHOST = "#22282D"
ON_BRAND = "#FFFFFF"


def rgb(h):
    h = h.lstrip("#")[:6]
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4)) + (255,)


img = Image.new("RGBA", (W * SS, H * SS), rgb(PAGE))
d = ImageDraw.Draw(img)


def font(size, bold=False):
    return ImageFont.truetype(FONT_B if bold else FONT, round(size * SS))


def tw(s, size, bold=False):
    return d.textlength(s, font=font(size, bold)) / SS


def text(x, y, s, size, color, bold=False, anchor="la"):
    d.text((x * SS, y * SS), s, font=font(size, bold), fill=rgb(color), anchor=anchor)


def rect(x, y, w, h, fill=None, r=0, stroke=None, sw=1):
    d.rounded_rectangle([x * SS, y * SS, (x + w) * SS, (y + h) * SS], radius=r * SS,
                        fill=rgb(fill) if fill else None,
                        outline=rgb(stroke) if stroke else None,
                        width=max(1, round(sw * SS)))


def wrap(s, size, max_w, bold=False):
    lines, cur = [], ""
    for word in s.split():
        trial = (cur + " " + word).strip()
        if tw(trial, size, bold) <= max_w or not cur:
            cur = trial
        else:
            lines.append(cur)
            cur = word
    if cur:
        lines.append(cur)
    return lines


SIDEBAR_W, ITEM_H = 225.0, 33.0
PLEFT, PRIGHT, PBOTTOM = 32.0, 40.0, 40.0
HEADER_H, SPACING, SPACING_X = 24.0, 24.0, 40.0
CONTENT_X = PLEFT + SIDEBAR_W + SPACING_X
CONTENT_W = W - CONTENT_X - PRIGHT

GROUPS = [
    ("LAUNCHER", ["Launcher settings", "Java", "Storage", "Appearance", "APIs", "Language"]),
    ("GAME", ["Minecraft settings", "Rust clients", "Accounts"]),
    ("ABOUT", ["Developer options", "Changelog"]),
]

# SettingsTab::icon() in layout/settings_shell.rs
SIDEBAR_ICONS = {
    "Launcher settings": "rocket-02",
    "Java": "code-snippet-02",
    "Storage": "database-01",
    "Appearance": "brush-01",
    "APIs": "key-01",
    "Language": "globe-01",
    "Minecraft settings": "sliders-04",
    "Rust clients": "cube-01",
    "Accounts": "users-01",
    "Developer options": "code-snippet-02",
    "Changelog": "refresh-ccw-02",
}

ICON_DIR = f"{ROOT}/packages/oneclient_app/assets/icons"


def _icon_paths(name):
    """Absolute-coordinate polylines for one bundled icon, from its SVG."""
    src = open(f"{ICON_DIR}/{name}.svg").read()
    out = []
    for d in re.findall(r'd="([^"]+)"', src):
        tokens = re.findall(r"[MmLlHhVvCcZz]|-?\d*\.?\d+", d)
        pts, cur, start, cmd, i = [], (0.0, 0.0), (0.0, 0.0), "M", 0
        while i < len(tokens):
            t = tokens[i]
            if t.isalpha():
                cmd = t
                i += 1
                if cmd in "Zz":
                    pts.append(start)
                    cur = start
                continue
            if cmd in "Mm":
                x, y = float(tokens[i]), float(tokens[i + 1]); i += 2
                cur = (x, y) if cmd == "M" else (cur[0] + x, cur[1] + y)
                if pts:
                    out.append(pts)
                pts = [cur]
                start = cur
                cmd = "L" if cmd == "M" else "l"
            elif cmd in "Ll":
                x, y = float(tokens[i]), float(tokens[i + 1]); i += 2
                cur = (x, y) if cmd == "L" else (cur[0] + x, cur[1] + y)
                pts.append(cur)
            elif cmd in "Hh":
                x = float(tokens[i]); i += 1
                cur = (x if cmd == "H" else cur[0] + x, cur[1])
                pts.append(cur)
            elif cmd in "Vv":
                y = float(tokens[i]); i += 1
                cur = (cur[0], y if cmd == "V" else cur[1] + y)
                pts.append(cur)
            elif cmd in "Cc":
                v = [float(n) for n in tokens[i:i + 6]]; i += 6
                x0, y0 = cur
                c1 = (v[0], v[1]) if cmd == "C" else (x0 + v[0], y0 + v[1])
                c2 = (v[2], v[3]) if cmd == "C" else (x0 + v[2], y0 + v[3])
                end = (v[4], v[5]) if cmd == "C" else (x0 + v[4], y0 + v[5])
                for k in (1, 2, 3, 4):
                    s_ = k / 4.0
                    bx = (1 - s_) ** 3 * x0 + 3 * (1 - s_) ** 2 * s_ * c1[0] \
                        + 3 * (1 - s_) * s_ ** 2 * c2[0] + s_ ** 3 * end[0]
                    by = (1 - s_) ** 3 * y0 + 3 * (1 - s_) ** 2 * s_ * c1[1] \
                        + 3 * (1 - s_) * s_ ** 2 * c2[1] + s_ ** 3 * end[1]
                    pts.append((bx, by))
                cur = end
            else:
                i += 1
        if pts:
            out.append(pts)
    return out


def icon(name, x, y, size, color):
    """Draws the real bundled asset, tinted, the way Icon does."""
    scale = size / 24.0
    for pts in _icon_paths(name):
        if len(pts) < 2:
            continue
        d.line([((x + px * scale) * SS, (y + py * scale) * SS) for px, py in pts],
               fill=rgb(color), width=max(1, round(2 * scale * SS)), joint="curve")


y = 16.0
for label, tabs in GROUPS:
    text(PLEFT + 6, y, label, 11, TEXT2, bold=True)
    y += 16
    for name in tabs:
        if name == "Rust clients":
            rect(PLEFT, y, SIDEBAR_W, ITEM_H, ELEVATED, r=7)
        ix, iy = PLEFT + 12, y + (ITEM_H - 18) / 2
        icon(SIDEBAR_ICONS[name], ix, iy, 18, TEXT)
        text(ix + 18 + 10, y + ITEM_H / 2, name, 14, TEXT, anchor="lm")
        y += ITEM_H + 6
    y += 10

for i, line in enumerate(["OneClient", "6.8.0-arch1-1", "AMD Ryzen 7 5800X", "32 GB total memory"]):
    text(PLEFT, H - PBOTTOM - 64 + i * 16, line, 12, TEXT2)

text(CONTENT_X, HEADER_H + 2, "Rust clients", 30, TEXT, bold=True)

SEARCH_W = min(max(CONTENT_W * 0.45, 120), 256)
sx = CONTENT_X + CONTENT_W - SEARCH_W
rect(sx, HEADER_H + 2, SEARCH_W, 37, CARD, r=8, stroke=BORDER)
icon("search-md", sx + 12, HEADER_H + 12, 16, TEXT2)
text(sx + 38, HEADER_H + 14, "Search settings", 14, TEXT2)

py = HEADER_H + 52 + SPACING
py += 16
text(CONTENT_X + 2, py, "RUNNING MINECRAFT IN RUST", 13, TEXT2, bold=True)
py += 18 + 8

intro = ("Community projects that rewrite Minecraft in Rust and run it as a "
         "native app. OneClient downloads and verifies Pomme for you; the "
         "others are linked so you always get their own build.")
for line in wrap(intro, 12, CONTENT_W):
    text(CONTENT_X, py, line, 12, TEXT2)
    py += 16
py += 8

VARIANT = __import__("sys").argv[1] if len(__import__("sys").argv) > 1 else "available"

PENDING = [
    dict(name="Pomme", status="0.2.13 ready  ·  31 MB", dot=BRAND,
         desc=("A Rust Minecraft client that can join 1.20 to 26.3 servers. "
               "Downloads are checked against the checksums the project publishes."),
         meta="GPL-3.0  ·  1.20 - 26.3", action="Install", kind="primary"),
    dict(name="Horizon", status="Download from the project", dot=TEXT2,
         desc=("Minecraft: Java Edition 26.3 rewritten in Rust. You need your own "
               "copy of the game, and the project ships its own launcher."),
         meta="LGPL-3.0  ·  26.3", action="Open website", kind="secondary"),
]

INSTALLED = [
    dict(name="Pomme", status="Update to 0.2.14", dot=SUCCESS,
         desc=("A Rust Minecraft client that can join 1.20 to 26.3 servers. "
               "Downloads are checked against the checksums the project publishes."),
         meta="GPL-3.0  ·  1.20 - 26.3", action="Update", kind="primary", folder=True),
    PENDING[1],
]

DOWNLOADING = [
    dict(name="Pomme", status="0.2.13 ready  ·  31 MB", dot=BRAND,
         desc=("A Rust Minecraft client that can join 1.20 to 26.3 servers. "
               "Downloads are checked against the checksums the project publishes."),
         meta="GPL-3.0  ·  1.20 - 26.3", action="Installing...", kind="primary",
         progress=(0.42, "Downloading 13 MB of 31 MB")),
    PENDING[1],
]

CARDS = {"installed": INSTALLED, "downloading": DOWNLOADING}.get(VARIANT, PENDING)
# the downloading card is taller: meta line + 20px bar block
PAD = 20 if VARIANT == "downloading" else 0

for c in CARDS:
    desc_w = CONTENT_W - 32 - 150 - 12 - 150
    lines = wrap(c["desc"], 12, desc_w)
    card_h = 16 + 20 + 4 + len(lines) * 16 + 3 + 14 + 16
    if c.get("progress"):
        card_h += 20
    rect(CONTENT_X, py, CONTENT_W, card_h, ELEVATED, r=12)

    ry = py + 16 + 10
    text(CONTENT_X + 16, ry, c["name"], 15.5, TEXT, bold=True, anchor="lm")
    nx = CONTENT_X + 16 + tw(c["name"], 15.5, True) + 8
    bw = tw(c["status"], 11) + 16 + 6 + 5 + 8
    rect(nx, ry - 9.5, bw, 19, GHOST, r=9.5)
    d.ellipse([(nx + 8) * SS, (ry - 2.5) * SS, (nx + 13) * SS, (ry + 2.5) * SS], fill=rgb(c["dot"]))
    text(nx + 18, ry, c["status"], 11, TEXT2, anchor="lm")

    dy = ry + 10 + 4
    for line in lines:
        text(CONTENT_X + 16, dy, line, 12, TEXT2)
        dy += 16
    text(CONTENT_X + 16, dy + 3, c["meta"], 11, TEXT2)

    label = c["action"]
    bwd = 24 + 14 + 6 + tw(label, 14)
    bx = CONTENT_X + CONTENT_W - 16 - bwd
    by = ry - 15
    if c["kind"] == "primary":
        rect(bx, by, bwd, 30, BRAND, r=8)
        fg = ON_BRAND
    else:
        rect(bx, by, bwd, 30, CARD, r=8, stroke=BORDER)
        fg = TEXT
    icon("download-01" if c["kind"] == "primary" else "link-external-01",
         bx + 12, by + 8, 14, fg)
    text(bx + 12 + 14 + 6, by + 15, label, 14, fg, anchor="lm")

    if c.get("progress"):
        frac, caption = c["progress"]
        bar_y = dy + 20
        rect(CONTENT_X + 16, bar_y, CONTENT_W - 32, 4, CARD, r=2)
        rect(CONTENT_X + 16, bar_y, (CONTENT_W - 32) * frac, 4, BRAND, r=2)
        text(CONTENT_X + 16, bar_y + 8, caption, 11, TEXT2)
        card_h += 20

    if c.get("folder"):
        fy = py + card_h + 4
        fw = 24 + 13 + 6 + tw("Show in folder", 12)
        rect(CONTENT_X, fy, fw, 26, None, r=6)
        icon("folder", CONTENT_X + 8, fy + 6.5, 13, TEXT)
        text(CONTENT_X + 8 + 13 + 6, fy + 13, "Show in folder", 12, TEXT, anchor="lm")
        py += 26 + 4

    py += card_h + 4

py += 16
bwd = 24 + 14 + 6 + tw("Refresh", 14)
rect(CONTENT_X, py, bwd, 30, CARD, r=8, stroke=BORDER)
icon("refresh-ccw-02", CONTENT_X + 12, py + 8, 14, TEXT)
text(CONTENT_X + 32, py + 15, "Refresh", 14, TEXT, anchor="lm")

img.convert("RGB").resize((W, H), Image.LANCZOS).save(OUT, "PNG")
print("wrote", OUT)
