# Reading Sources

Save a note, recording, image or document before you have a Product. Provost keeps the original in the owner's library. Open a Source to see the text Provost could read and any warnings. Add a description or a transcript if the reading misses something important. Select both Sources when you organize the work.

Reading files happens on the machine running the Provost kernel. Saving a web address records the address only. Paste the relevant text if you want Provost to consider it. The readers need no online service and do not download models.

**Files and recordings are organized automatically.** Before adding one, check what you are sharing, including text in screenshots. Provost saves the original first, then sends available readings, previews and relevant work context to the installation's default agent. Starting from Products can include context across all Products. Open one Product first to limit the work context to that Product. The agent may use a remote provider and your normal billing applies. **Save only** skips the organizing turn for notes and links. To organize them later, select them and choose **Organize with Agent**. New Products appear paused in **Products**. Changes to existing Products wait for your approval. Follow citations to compare the Agent’s interpretation with the originals.

**What Product agents can read.** Once you file a Source with a Product, its agents can [read the original bytes](../kernel/README.md#reading-sources-with-a-product-token), even when the reading is partial or the plan has no citation for that file. This includes notes saved directly to that Product. A variation inherits the Sources available at its starting point. Agents may send material they consult to the provider you selected. Use **Save only** from **Products** for a note or link you want to leave unassigned.

A reading, transcript or preview can miss details. The original stays unchanged. Agents can compare it with the working specification and reconsider earlier assumptions. A web reference preserves the address alone.

## What the local readers can use

UTF-8 notes and text files work without additional software. This includes Markdown, CSV, JSON, code, SRT and WebVTT. Readings keep original line numbers. Other formats use Python 3 and the optional commands below. Install any needed tools on the kernel machine where the Provost process can find them on its `PATH`.

| Source | What Provost reads | Optional tools beyond Python 3 |
| --- | --- | --- |
| DOCX, PPTX, XLSX and their macro-enabled variants | Paragraphs, slides, or sheet names, rows and cells. Macros stay inactive. Formulas use the values saved in the workbook. | None |
| ODT, ODP and ODS | Paragraphs or spreadsheet records | None |
| Older Word files and rich text | Converted paragraphs | `antiword` for DOC or `pandoc` with sandbox support for RTF |
| PDF | Text by page. Scans can use page previews and optical character recognition (OCR). | Poppler's `pdftotext` and `pdftoppm`, or Ghostscript's `gs`. Add `tesseract` for OCR. |
| Images | A still preview and visible words if OCR succeeds | `ffmpeg` and optionally `tesseract` |
| Video | Timestamped samples, visible words and the first convertible subtitle track. Speech transcription is a fallback. | `ffmpeg`, `ffprobe`, optionally `tesseract` and Whisper |
| Audio | A time-coded machine transcript if available | `ffmpeg`, `ffprobe` and Whisper |

Codex and Claude Code can receive JPEG previews when the selected model accepts images. Antigravity uses the text, including OCR and captions. Video samples can miss a quick interaction. Add a screenshot or a note with the time of an important moment.

## Local speech transcription

Use a trusted, already installed model. Set `PROVOST_WHISPER_MODEL` in the environment that starts the kernel to the full path of the model file. You can also set `whisper_model` in the installation’s `settings.json`. The environment takes precedence.

- A `.pt` model needs OpenAI Whisper's `whisper` command. If the variable is unset, Provost looks for `base.pt`, `tiny.pt`, `base.en.pt` or `tiny.en.pt` in the local Whisper cache under `$XDG_CACHE_HOME/whisper` or `~/.cache/whisper`.
- A whisper.cpp `.bin` model needs `whisper-cli` or an FFmpeg build with the `whisper` filter.

Save a short sample and check the transcript in Sources. The local reader tries the first ten minutes and allows up to 40 seconds for transcription. A small CPU model works best. If words are missing, attach a corrected transcript or captions.

## Limits and recovery

Each reading is limited to 120,000 characters. Organizing shares a text budget across the selected Sources. Up to twelve visual previews can accompany one turn. Short readings leave more room for longer ones. The organizer reports when the selection was shortened. You can organize related files in smaller groups. If an original yields neither usable text nor a preview, the Agent cannot cite it. You can still keep and link it yourself. The readers keep up to six video samples or the first six scanned pages for visual review. A preview is at most 512 KiB. PDF text extraction covers up to 64 pages. ZIP-based Office files are limited to 96 MiB, with up to 8 MiB per XML part and 24 MiB of XML in total.

Interrupted transfers can resume with the same upload ID and next byte offset. A new upload clears incomplete transfers idle for a week. Saved originals do not expire.

If a format is unsupported, encrypted or too large, or a reader runs out of time, the original remains available. Save a text export, smaller excerpt or converted copy as another Source. Installing a reader affects new readings. To use it for a previously saved file, upload the file again.
