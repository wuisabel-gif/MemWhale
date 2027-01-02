"""Read one explanation from stdin and stream a local PNG, MP4 or PPTX to stdout."""

import io
import json
import math
import os
import subprocess
import sys
from pathlib import Path
from typing import NamedTuple

WIDTH, HEIGHT = 1280, 720
OCEAN, MINT = "062735", "66E7CC"


class Block(NamedTuple):
    text: str
    lines: list
    font: object
    step: int
    color: str
    y: int
    width: int


def typeface(text, bold):
    from PIL import ImageFont

    mac = Path("/System/Library/Fonts")
    win = Path(os.environ.get("WINDIR", "C:/Windows")) / "Fonts"
    linux = Path("/usr/share/fonts")
    weight = "Bold" if bold else "Regular"
    fonts = [
        mac / ("Supplemental/Arial Bold.ttf" if bold else "Supplemental/Arial.ttf"),
        win / ("arialbd.ttf" if bold else "arial.ttf"),
        linux / "truetype/dejavu" / ("DejaVuSans-Bold.ttf" if bold else "DejaVuSans.ttf"),
        linux / "truetype/noto" / f"NotoSans-{weight}.ttf",
        mac / ("ヒラギノ角ゴシック W6.ttc" if bold else "ヒラギノ角ゴシック W3.ttc"),
        mac / "Hiragino Sans GB.ttc",
        mac / "Supplemental/Arial Unicode.ttf",
        win / "msyh.ttc",
        win / "meiryo.ttc",
        linux / "opentype/noto" / f"NotoSansCJK-{weight}.ttc",
    ]
    for path in fonts:
        if path.is_file():
            font = ImageFont.truetype(str(path), 32)
            missing = bytes(font.getmask("\U0010ffff"))
            if all(bytes(font.getmask(c)) != missing for c in set(text) if not c.isspace()):
                return font
    sys.exit("No suitable font for this text. Install DejaVu Sans or Noto Sans CJK.")


def fit(text, size, bold, width):
    face = typeface(text, bold)
    widths = {c: face.getlength(c) / face.size for c in set(text)}
    total = sum(widths[c] for c in text)
    for pixels in range(size, 15, -2):
        step = round(pixels * 1.3)
        rows = max(1, math.ceil(total * pixels / width))
        if rows * step > 180:
            continue
        limit = min(width / pixels, total / rows + 1) if " " not in text else width / pixels
        lines = []
        rest = text
        while rest:
            used = 0
            cut = len(rest)
            for i, c in enumerate(rest):
                used += widths[c]
                if used > limit:
                    cut = rest.rfind(" ", 0, i + 1)
                    if cut < 1:
                        cut = max(1, i)
                    break
            lines.append(rest[:cut].rstrip())
            rest = rest[cut:].lstrip()
        if len(lines) * step <= 180:
            return lines, face.font_variant(size=pixels), step
    sys.exit("Explanation is too long to display. Try a shorter wording.")


def layout(lesson):
    fields = [
        (lesson["title"], 84, "FFFFFF"),
        (lesson["meaning"], 46, "D6E9EE"),
        (lesson["example"], 40, MINT),
    ]
    blocks = []
    y = 0
    for i, (text, size, color) in enumerate(fields):
        if text:
            if i == 2 and lesson["diagram"]:
                y = max(y, 250)
            width = 630 if i < 2 and lesson["diagram"] else 1030
            lines, font, step = fit(text, size, i == 0, width)
            y += (0, 16, 42)[i]
            blocks.append(Block(text, lines, font, step, color, y, width))
            y += step * len(lines)
    return blocks, (HEIGHT - y) // 2


def diagram(kind, highlight):
    from PIL import Image, ImageDraw

    image = Image.new("RGB", (390, 250), "#" + OCEAN)
    draw = ImageDraw.Draw(image)
    ink, accent = "#719FAC", "#" + MINT
    if kind == "wireframe":
        draw.rounded_rectangle((1, 1, 388, 248), 14, outline=ink, width=3)
        draw.line((1, 40, 388, 40), ink, 2)
        for x in (19, 34, 49):
            draw.ellipse((x, 17, x + 6, 23), fill=ink)
        draw.rounded_rectangle((25, 61, 365, 103), 21,
                               outline=accent if highlight else ink, width=4)
        if highlight:
            draw.ellipse((44, 74, 57, 87), outline=accent, width=3)
            draw.line((56, 86, 63, 93), accent, 3)
        for x in (26, 146, 266):
            draw.rectangle((x, 127, x + 98, 184), fill="#224B5A")
            for y, length in ((199, 98), (214, 61)):
                draw.line((x, y, x + length, y), ink, 5)
    elif kind == "spacing":
        for x, gap in ((12, 32), (215, 62)):
            for i in range(4):
                y = 28 + i * gap
                draw.line((x, y, x + (141 if i < 3 else 86), y), ink, 9)
        if highlight:
            for y in (34, 96, 158):
                draw.line((372, y, 372, y + 50), accent, 3)
                for end, dy in ((y, 9), (y + 50, -9)):
                    draw.line((363, end + dy, 372, end, 381, end + dy), accent, 3)
    return image


def frames(blocks, top, kind):
    from PIL import Image, ImageDraw

    image = Image.new("RGB", (WIDTH, HEIGHT), "#" + OCEAN)
    draw = ImageDraw.Draw(image)
    draw.rectangle((96, top - 40, 180, top - 33), "#" + MINT)
    for i, block in enumerate(blocks):
        y = block.y + top
        if kind and i > 0:
            image.paste(diagram(kind, i == 2), (794, top))
        if i == 2:
            draw.rectangle((96, y + 5, 101, y + block.step * len(block.lines) - 5), "#" + MINT)
        for line in block.lines:
            draw.text((126 if i == 2 else 96, y + block.step // 2), line,
                      fill="#" + block.color, font=block.font, anchor="lm")
            y += block.step
        yield image.copy()


def video(images, blocks):
    from PIL import Image

    command = [
        "ffmpeg", "-loglevel", "error", "-f", "image2pipe", "-framerate", "12",
        "-c:v", "png", "-i", "pipe:0", "-an", "-c:v", "libx264", "-pix_fmt", "yuv420p",
        "-movflags", "frag_keyframe+empty_moov+default_base_moof", "-f", "mp4", "pipe:1",
    ]
    try:
        with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
            previous = None
            for image, block in zip(images, blocks):
                if previous:
                    for step in range(1, 6):
                        Image.blend(previous, image, step / 6).save(encoder.stdin, "PNG")
                still = io.BytesIO()
                image.save(still, "PNG")
                seconds = max(4 if previous else 2, len(block.text) // 14)
                for _ in range(seconds * 12):
                    encoder.stdin.write(still.getvalue())
                previous = image
    except FileNotFoundError:
        sys.exit("Video export requires FFmpeg with libx264 on PATH.")
    except BrokenPipeError:
        sys.exit("Video encoding failed. Check that FFmpeg includes libx264.")
    if encoder.returncode:
        sys.exit("Video encoding failed. Check that FFmpeg includes libx264.")


def slides(blocks, top, kind):
    from pptx import Presentation
    from pptx.dml.color import RGBColor
    from pptx.enum.shapes import MSO_SHAPE
    from pptx.enum.text import MSO_ANCHOR, MSO_AUTO_SIZE
    from pptx.util import Pt

    def px(n):
        return Pt(n * 0.75)

    def accent(x, y, w, h):
        rect = slide.shapes.add_shape(MSO_SHAPE.RECTANGLE, px(x), px(y), px(w), px(h))
        rect.fill.solid()
        rect.fill.fore_color.rgb = RGBColor.from_string(MINT)
        rect.line.fill.background()

    deck = Presentation()
    deck.slide_width, deck.slide_height = px(WIDTH), px(HEIGHT)
    for count in range(2, len(blocks) + 1):
        slide = deck.slides.add_slide(deck.slide_layouts[6])
        slide.background.fill.solid()
        slide.background.fill.fore_color.rgb = RGBColor.from_string(OCEAN)
        accent(96, top - 40, 84, 7)
        if kind:
            picture = io.BytesIO()
            diagram(kind, count == 3).save(picture, "PNG")
            slide.shapes.add_picture(picture, px(794), px(top), px(390), px(250))
        for i, block in enumerate(blocks[:count]):
            height = len(block.lines) * block.step
            x = 126 if i == 2 else 96
            if i == 2:
                accent(96, top + block.y + 5, 5, height - 10)
            frame = slide.shapes.add_textbox(
                px(x), px(top + block.y), px(block.width + 28), px(height)
            ).text_frame
            frame.margin_left = frame.margin_right = frame.margin_top = frame.margin_bottom = 0
            frame.word_wrap = True
            frame.auto_size = MSO_AUTO_SIZE.TEXT_TO_FIT_SHAPE
            frame.vertical_anchor = MSO_ANCHOR.MIDDLE
            frame.text = block.text
            style = frame.paragraphs[0].font
            style.name = block.font.getname()[0]
            style.size = px(block.font.size)
            style.bold = i == 0
            style.color.rgb = RGBColor.from_string(block.color)
    deck.save(sys.stdout.buffer)


lesson = json.load(sys.stdin.buffer)
try:
    blocks, top = layout(lesson)
    kind = lesson["diagram"]
    if lesson["format"] == "pptx":
        slides(blocks, top, kind)
    elif lesson["format"] == "mp4":
        video(frames(blocks, top, kind), blocks)
    else:
        *_, picture = frames(blocks, top, kind)
        picture.save(sys.stdout.buffer, "PNG")
except ImportError as error:
    package = "Pillow" if error.name == "PIL" else "python-pptx"
    sys.exit(f"Install {package} in your active Python environment for this export.")
except (OSError, ValueError):
    sys.exit("Could not render the explanation. Check your fonts and Python packages.")
