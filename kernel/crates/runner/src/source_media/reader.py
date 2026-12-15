"""Embedded by source_media.rs and launched privately with python3 -I -S.

Only the runner selects the kind, original path, operation and local model.
No files from an archive are unpacked. External readers are optional.
"""
import json
import math
import os
from pathlib import Path
import re
import resource
import shutil
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET
import zipfile

KIND, SOURCE, MODE, MODEL = sys.argv[1:]
PREVIEW = MODE == "preview"
DEADLINE = time.monotonic() + (18 if PREVIEW else 57)
MIB = 1024 * 1024
LIMIT = 120_000
MAX_PAGES = 64
MAX_FRAMES = 6
parts, warnings = [], []
length = 0


def warn(message):
    if message not in warnings:
        warnings.append(message)


def add(location, value):
    global length
    value = " ".join(value.split())
    if not value:
        return
    line = f"{location} | {value}\n"
    parts.append(line[:LIMIT - length])
    length += len(line)
    if length >= LIMIT:
        warn("This reading was shortened. The original is complete.")
        raise StopIteration


def limit(kind, value):
    # Do not increase a tighter limit inherited from the host.
    soft, hard = resource.getrlimit(kind)
    if soft == resource.RLIM_INFINITY or value < soft:
        resource.setrlimit(kind, (min(value, hard) if hard != resource.RLIM_INFINITY else value, hard))


def run(args, seconds=6, speech=False):
    # A child can produce neither unbounded pipe buffers nor a large file.
    def constrain():
        if not speech:
            limit(resource.RLIMIT_FSIZE, 3 * MIB)
            limit(resource.RLIMIT_AS, 896 * MIB)
        limit(resource.RLIMIT_CPU, 120 if speech else 15)

    timeout = min(seconds, DEADLINE - time.monotonic())
    if timeout <= 0:
        return None
    try:
        with tempfile.TemporaryFile() as out:
            subprocess.run(args, stdin=subprocess.DEVNULL, stdout=out, stderr=subprocess.DEVNULL,
                           timeout=timeout, check=True, preexec_fn=constrain)
            out.seek(0)
            return out.read(2 * MIB)
    except (OSError, subprocess.SubprocessError):
        return None


# Office packages. XML part names must resolve to entries in this archive.
def name(node):
    return node.tag.rsplit("}", 1)[-1]


def nodes(root, tag):
    return (n for n in root.iter() if name(n) == tag)


def fragments(root, tag):
    return "".join(n.text or "" for n in nodes(root, tag))


def office():
    if os.stat(SOURCE).st_size > 96 * MIB:
        return warn("This Office file exceeds the local reader’s 96 MiB limit. Include a text export.")
    with zipfile.ZipFile(SOURCE) as archive:
        budget = 24 * MIB

        def xml(part):
            nonlocal budget
            entry = archive.getinfo(part)
            if not 0 < entry.file_size <= min(8 * MIB, budget):
                raise ValueError
            budget -= entry.file_size
            data = archive.read(entry)
            # No custom entities, external documents or document type definitions.
            if b"<!DOCTYPE" in data.replace(b"\0", b"").upper():
                raise ValueError
            return ET.fromstring(data)

        def ordered_parts(root, book, kind):
            # Slide and sheet filenames need not match the order the owner sees.
            rels = xml(f"{root}/_rels/{book}.xml.rels")
            targets = {rel.get("Id"): rel.get("Target", "") for rel in rels
                       if rel.get("TargetMode") != "External"}
            for i, item in enumerate(nodes(xml(f"{root}/{book}.xml"), kind), 1):
                key = next((v for k, v in item.attrib.items() if k.endswith("}id")), "")
                path = targets[key].lstrip("/")
                yield i, item, path if path.startswith(root + "/") else root + "/" + path

        if KIND == "document":
            for i, para in enumerate(nodes(xml("word/document.xml"), "p"), 1):
                add(f"Paragraph {i}", fragments(para, "t"))
        elif KIND == "slides":
            for i, _, path in ordered_parts("ppt", "presentation", "sldId"):
                if not path.startswith("ppt/slides/"):
                    raise ValueError
                for para in nodes(xml(path), "p"):
                    add(f"Slide {i}", fragments(para, "t"))
        elif KIND == "opendocument":
            body = xml("content.xml")
            if next(nodes(body, "spreadsheet"), None) is not None:
                for i, table in enumerate(nodes(body, "table"), 1):
                    title = next((v for k, v in table.attrib.items() if k.endswith("}name")), i)
                    for j, row in enumerate(nodes(table, "table-row"), 1):
                        add(f"Sheet {str(title)[:80]}, record {j}",
                            " | ".join("".join(cell.itertext()) for cell in row))
            else:
                for i, para in enumerate((n for n in body.iter() if name(n) in ("p", "h")), 1):
                    add(f"Paragraph {i}", "".join(para.itertext()))
        else:
            strings = []
            if "xl/sharedStrings.xml" in archive.namelist():
                strings = [fragments(si, "t") for si in nodes(xml("xl/sharedStrings.xml"), "si")]
            for index, sheet, path in ordered_parts("xl", "workbook", "sheet"):
                title = sheet.get("name", str(index))[:80]
                if not path.startswith("xl/worksheets/"):
                    warn("A sheet without worksheet data was skipped.")
                    continue
                for i, row in enumerate(nodes(xml(path), "row"), 1):
                    values = []
                    row_size = 0
                    for cell in nodes(row, "c"):
                        value = fragments(cell, "v")
                        if cell.get("t") == "s":
                            value = strings[int(value)]
                        elif cell.get("t") == "inlineStr":
                            value = fragments(cell, "t")
                        formula = fragments(cell, "f")
                        if formula:
                            value += " (=" + formula + ")"
                        if value:
                            values.append(f"{cell.get('r', '')} {value}")
                            row_size += len(values[-1])
                        if row_size >= LIMIT or len(values) >= 1024:
                            warn("A long spreadsheet row was shortened.")
                            break
                    add(f"Sheet {title}, row {row.get('r', i)}", " | ".join(values))
            warn("Spreadsheet values are stored values. Formulas have not been recalculated.")


def legacy():
    if KIND == "rtf":
        args = ["pandoc", "--sandbox", "-f", "rtf", "-t", "plain", "--wrap=none", SOURCE]
    else:
        args = ["antiword", SOURCE]
    text = run(args)
    if not text:
        return warn(f"Could not read this file with {args[0]}. Include a DOCX or text export.")
    for i, para in enumerate(re.split(r"\n\s*\n", text.decode("utf-8", "replace")), 1):
        add(f"Paragraph {i}", para)


def frame(number, jpeg):
    if jpeg and len(jpeg) <= 512 * 1024 and jpeg.startswith(b"\xff\xd8") and jpeg.endswith(b"\xff\xd9"):
        path = Path(f"frame-{number}.jpg")
        path.write_bytes(jpeg)
        return path


def ocr(image, where):
    if shutil.which("tesseract"):
        text = run(["tesseract", str(image), "stdout"], seconds=4)
        if text:
            add(where + " (OCR)", text.decode("utf-8", "replace"))


def pdf():
    with open(SOURCE, "rb") as f:
        if not f.read(1024).lstrip().startswith(b"%PDF-"):
            return warn("This file has no readable PDF header.")
    if not PREVIEW:
        text = run(["pdftotext", "-layout", "-enc", "UTF-8", "-l", str(MAX_PAGES + 1), SOURCE, "-"])
        if text:
            pages = text.decode("utf-8", "replace").rstrip("\f").split("\f")
        elif run(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=txtwrite",
                  f"-dLastPage={MAX_PAGES + 1}", "-sOutputFile=page-%d.txt", SOURCE]) is not None:
            pages = []
            for i in range(1, MAX_PAGES + 2):
                page = Path(f"page-{i}.txt")
                if not page.is_file():
                    break
                with page.open("rb") as f:
                    pages.append(f.read(500_000).decode("utf-8", "replace"))
                if sum(map(len, pages)) > 2 * LIMIT:
                    warn("Only part of this PDF could be read.")
                    break
        else:
            pages = []
        if len(pages) > MAX_PAGES:
            warn(f"Only the first {MAX_PAGES} PDF pages were read.")
        for i, page in enumerate(pages[:MAX_PAGES], 1):
            add(f"Page {i}", page)
        if parts:
            if any(not p.strip() for p in pages):
                warn("Some PDF pages have no extractable text. Check those pages in the original.")
            return
        warn("No embedded text was read. Check the first six pages visually or include a text export.")
        if not shutil.which("tesseract"):
            return
    if shutil.which("pdftoppm"):
        run(["pdftoppm", "-jpeg", "-scale-to", "1350", "-l", str(MAX_FRAMES), SOURCE, "page"])
    else:
        # A square canvas lets landscape scans fit without rotating text sideways.
        run(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=jpeg", "-dJPEGQ=78",
             "-dPDFFitPage", "-dFIXEDMEDIA", "-g1350x1350", f"-dLastPage={MAX_FRAMES}",
             "-sOutputFile=page-%d.jpg", SOURCE])
    for path in sorted(Path.cwd().glob("page-*.jpg"))[:MAX_FRAMES]:
        number = int(path.stem.split("-")[-1])
        page = frame(number - 1, path.read_bytes())
        if page and not PREVIEW:
            ocr(page, f"Page {number}")


# Restrict probing and decoding to self-contained formats. Never accept
# playlist, concat, image-sequence or other indirect inputs.
INPUT = ["-protocol_whitelist", "file,pipe", "-format_whitelist",
         "mov,matroska,avi,mpeg,mpegts,ogg,mp3,flac,wav,aac,aiff,mjpeg,jpeg_pipe,"
         "png_pipe,bmp_pipe,webp_pipe,tiff_pipe,gif,apng,avif,heif"]
FFMPEG = ["ffmpeg", "-v", "error", "-nostdin", "-threads", "1", "-filter_threads", "1",
          "-max_alloc", "96000000"] + INPUT


def stamp(t):
    return f"{int(t // 3600):02d}:{int(t // 60 % 60):02d}:{int(t % 60):02d}.{int(t * 1000 % 1000):03d}"


def visuals(duration):
    if duration:
        count = min(MAX_FRAMES, max(2, math.ceil(duration / 5)))
        moments = [i * duration / count for i in range(count)]
    else:
        # Some browser recordings omit duration data.
        moments = [0, 3, 10, 30, 60, 120] if KIND == "video" else [0]
    times = []
    for i, moment in enumerate(moments):
        seek = ["-ss", stamp(moment)] if moment else []
        image = frame(i, run(FFMPEG + seek + ["-i", SOURCE, "-frames:v", "1", "-vf",
            r"scale=min(1200\,iw):min(1200\,ih):force_original_aspect_ratio=decrease",
            "-c:v", "mjpeg", "-q:v", "4", "-f", "image2pipe", "-"], seconds=3))
        if image:
            times.append(stamp(moment))
            if not PREVIEW:
                ocr(image, "Frame " + stamp(moment) if KIND == "video" else "Image")
        elif not duration:
            break
    if not times:
        warn("No preview was decoded. Check FFmpeg or include an image or description.")
    elif KIND == "video":
        add("Sampled frames", ", ".join(times))
        warn("Video previews are samples. Confirm details against the recording.")
    elif not parts and not PREVIEW:
        warn("No image text was read. Visual review needs an agent that accepts images.")


def speech(duration):
    if not MODEL or not shutil.which("ffmpeg"):
        return None
    # Only a pre-existing model chosen on this machine can be used. Never
    # pass a model name that a CLI would try to download.
    wav = "speech.wav"
    if run(FFMPEG + ["-i", SOURCE, "-t", "600", "-ar", "16000", "-ac", "1", "-vn", wav],
           speech=True) is None:
        return None
    if not duration or duration > 600:
        warn("Local transcription covers at most the first ten minutes.")
    if MODEL.endswith(".pt") and shutil.which("whisper"):
        args = ["whisper", wav, "--model", MODEL, "--device", "cpu", "--fp16", "False",
                "--threads", "2", "--output_format", "srt", "--verbose", "False"]
    elif MODEL.endswith(".bin"):
        if shutil.which("whisper-cli"):
            args = ["whisper-cli", "-m", MODEL, "-f", wav, "-l", "auto", "-t", "2", "-osrt",
                    "-of", "speech"]
        else:
            # Never interpolate a path in FFmpeg filter syntax.
            os.symlink(MODEL, "model.bin")
            args = FFMPEG + ["-i", wav, "-af", "whisper=model=model.bin:use_gpu=false:"
                             "destination=speech.srt:format=srt", "-f", "null", "-"]
    else:
        return None
    output = run(args, 40, speech=True)
    transcript = Path("speech.srt")
    if transcript.is_file():
        if output is None or transcript.stat().st_size > 500_000:
            warn("The machine transcript is incomplete.")
        with transcript.open("rb") as f:
            return f.read(500_000)


def media():
    global SOURCE
    # A fixed, extensionless name prevents sequence and filename expansion.
    os.symlink(SOURCE, "original")
    SOURCE = "original"
    if KIND == "image":
        visuals(0)
        return
    metadata = run(["ffprobe", "-v", "error"] + INPUT + ["-show_entries",
                   "format=duration:stream=codec_type", "-of", "json", SOURCE])
    info = json.loads(metadata or b"{}")
    kinds = {s["codec_type"] for s in info.get("streams", []) if "codec_type" in s}
    duration = float(info.get("format", {}).get("duration", 0))
    if not 0 < duration < 864000:
        duration = 0
    if KIND == "video" and ("video" in kinds or not kinds):
        visuals(duration)
    if PREVIEW:
        return
    captions = None
    if not kinds or "subtitle" in kinds:
        captions = run(FFMPEG + ["-i", SOURCE, "-map", "0:s:0", "-f", "srt", "-"])
    label = "Captions"
    if not captions and (not kinds or "audio" in kinds):
        captions = speech(duration)
        label = "Machine transcript"
        if not captions:
            warn("Speech was not transcribed. Include captions or a transcript, or check FFmpeg and a local Whisper model.")
    if captions:
        for block in re.split(r"\n\s*\n", captions.decode("utf-8", "replace")):
            lines = block.strip().splitlines()
            if len(lines) >= 3 and "-->" in lines[1]:
                add(label + " " + lines[1], " ".join(lines[2:]))
            else:
                add(label, block)


try:
    limit(resource.RLIMIT_CORE, 0)
    limit(resource.RLIMIT_AS, 6 * 1024 * MIB if MODEL and KIND in ("video", "audio") else 896 * MIB)
    limit(resource.RLIMIT_FSIZE, 20 * MIB)
    os.environ.update(OMP_NUM_THREADS="2", OPENBLAS_NUM_THREADS="1", HF_HUB_OFFLINE="1")
    if KIND == "pdf":
        pdf()
    elif KIND in ("rtf", "legacy"):
        legacy()
    elif KIND in ("image", "audio", "video"):
        media()
    else:
        office()
except StopIteration:
    pass
except Exception:
    warn("Some content could not be read. Check the file format or include a text export.")
if not parts and not warnings and not PREVIEW:
    warn("No text was found. Include a description or text export.")
print(json.dumps(dict(text="".join(parts), warning=" ".join(warnings) or None),
                 ensure_ascii=False))
