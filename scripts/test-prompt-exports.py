"""Run after building mw with Pillow, python-pptx and FFmpeg on PATH."""

import json
import os
from pathlib import Path
import subprocess
import tempfile

from PIL import Image
from pptx import Presentation

mw = Path("target/debug/mw").resolve()
with tempfile.TemporaryDirectory() as directory:
    root = Path(directory)
    env = dict(os.environ, MEMORYWHALE_DATA_DIR=str(root / "data"))

    def export(name, query):
        run = subprocess.run(
            [mw, "prompt", "--explain-to", name, "-"],
            cwd=root, env=env, text=True, input=query, capture_output=True,
        )
        assert run.returncode == 0, run.stderr
        assert run.stdout.strip() == name
        file = root / name
        if os.name == "posix":
            assert file.stat().st_mode & 0o077 == 0
        return file

    with Image.open(export("lesson one.PNG", "próximos pasos")) as picture:
        assert picture.format == "PNG" and picture.size == (1280, 720)
        assert picture.convert("L").getextrema()[1] > 220

    slides = Presentation(export("lesson.pptx", "wireframe")).slides
    assert len(slides) == 2
    for index, slide in enumerate(slides):
        text = " ".join(s.text for s in slide.shapes if s.has_text_frame)
        assert "A wireframe shows" in text
        assert ("search bar" in text) == (index == 1)
        assert any(hasattr(s, "image") for s in slide.shapes)

    video = export("lesson.mp4", "wireframe")
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_streams", "-of", "json", video
    ]))["streams"]
    assert len(streams) == 1 and streams[0]["codec_name"] == "h264"
    assert float(streams[0]["duration"]) > 8
    frames = subprocess.check_output([
        "ffmpeg", "-v", "error", "-i", video, "-vf", "fps=1,scale=32:18",
        "-pix_fmt", "gray", "-f", "rawvideo", "pipe:1",
    ])
    size = 32 * 18
    assert sum(frames[:size]) < sum(frames[4*size:5*size]) < sum(frames[-size:])
    assert not (root / "data").exists()

    subprocess.run(
        [mw, "prompt", "--teach", "one office", "a branch", "A local office."],
        cwd=root, env=env, check=True,
    )
    saved = Presentation(export("saved.pptx", "a branch"))
    assert len(saved.slides) == 1
    assert any(s.has_text_frame and "A local office." in s.text for s in saved.slides[0].shapes)

print("ok: exported a picture, silent video and editable slides")
