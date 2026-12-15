use super::*;
use std::fs;

fn extract(path: &Path, name: &str) -> Extraction {
    super::extract(path, name, None)
}

fn installed(tool: &str) -> bool {
    Command::new(tool).arg("-version").output().is_ok()
}

#[test]
fn original_line_numbers_unicode_and_truncation() {
    let dir = private_dir().unwrap();
    assert_eq!(
        fs::metadata(dir.path()).unwrap().permissions().mode() & 0o077,
        0
    );
    let path = dir.path().join("source");
    fs::write(&path, "\u{feff}First line\r\n\r\n  Café 🍩\n").unwrap();
    let result = extract(&path, "plan.txt");
    assert!(result.warning.is_none());
    assert_eq!(result.text, "Line 1 | First line\nLine 3 |   Café 🍩\n");
    assert!(images(&path, "plan.txt").is_empty());
    fs::write(&path, "🍩".repeat(LIMIT + 10)).unwrap();
    let result = extract(&path, "raw");
    assert_eq!(result.text.chars().count(), LIMIT);
    assert!(result.warning.unwrap().contains("shortened"));
}

#[test]
fn unreadable_sources_are_not_evidence() {
    let dir = private_dir().unwrap();
    let path = dir.path().join("source");
    for (name, contents) in [
        ("notes.txt", &b"a\0b"[..]),
        ("bad", &b"\xff\xfe\x80"[..]),
        ("empty.md", &b"   "[..]),
        ("wrong.pdf", &b"<html>hi</html>"[..]),
        ("wrong.docx", &b"hello"[..]),
        ("broken.png", &b"not an image"[..]),
    ] {
        fs::write(&path, contents).unwrap();
        let result = extract(&path, name);
        assert!(result.text.is_empty());
        assert!(result.warning.is_some());
        assert!(images(&path, name).is_empty());
    }
}

#[test]
fn local_office_readings_keep_references_and_reject_entities() {
    if !installed("python3") {
        return;
    }
    let dir = private_dir().unwrap();
    let path = |name: &str| dir.path().join(name);
    assert!(Command::new("python3").args(["-I","-S","-c",r#"
from zipfile import ZipFile
with ZipFile("word", "w") as doc:
    doc.writestr("word/document.xml", '<doc><p/><p><t>Reduce </t><t>churn</t></p></doc>')
with ZipFile("bad", "w") as doc:
    doc.writestr("word/document.xml", '<!DOCTYPE doc [<!ENTITY x "unsafe">]><doc><p><t>&x;</t></p></doc>')
with ZipFile("book", "w") as doc:
    doc.writestr("xl/workbook.xml", '<sheets xmlns:r="urn:r"><sheet r:id="1" name="Users"/></sheets>')
    doc.writestr("xl/_rels/workbook.xml.rels", '<rels><rel Id="1" Target="worksheets/sheet1.xml"/></rels>')
    doc.writestr("xl/sharedStrings.xml", '<s><si><t>Goal</t></si></s>')
    doc.writestr("xl/worksheets/sheet1.xml", '<doc><row r="4"><c r="A4" t="s"><v>0</v></c><c r="B4"><f>1+2</f><v>3</v></c></row></doc>')
with ZipFile("slides", "w") as doc:
    doc.writestr("ppt/presentation.xml", '<p xmlns:r="urn:r"><sldId r:id="4"/></p>')
    doc.writestr("ppt/_rels/presentation.xml.rels", '<rels><rel Id="4" Target="slides/slide2.xml"/></rels>')
    doc.writestr("ppt/slides/slide2.xml", '<s><p><t>Fast search</t></p></s>')
with ZipFile("odt", "w") as doc:
    doc.writestr("content.xml", '<doc><p>New <span>buyers</span></p></doc>')
"#]).current_dir(dir.path()).status().unwrap().success());
    assert_eq!(
        extract(&path("word"), "r.DOCX").text,
        "Paragraph 2 | Reduce churn\n"
    );
    let denied = extract(&path("bad"), "r.docx");
    assert!(denied.text.is_empty() && denied.warning.is_some());
    assert_eq!(
        extract(&path("book"), "r.xlsx").text,
        "Sheet Users, row 4 | A4 Goal | B4 3 (=1+2)\n"
    );
    assert_eq!(
        extract(&path("slides"), "r.pptx").text,
        "Slide 1 | Fast search\n"
    );
    assert_eq!(
        extract(&path("odt"), "r.odt").text,
        "Paragraph 1 | New buyers\n"
    );
}

#[test]
fn video_reads_captions_and_returns_bounded_jpeg_frames() {
    if !["ffmpeg", "ffprobe", "python3"].into_iter().all(installed) {
        return;
    }
    let dir = private_dir().unwrap();
    let path = dir.path().join("source");
    fs::write(
        dir.path().join("sub.srt"),
        "1\n00:00:00,000 --> 00:00:01,500\nFind every delivery.\n\n",
    )
    .unwrap();
    assert!(
        Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=s=320x200:d=2:r=2",
                "-i",
                "sub.srt",
                "-c:v",
                "mpeg4",
                "-c:s",
                "srt",
                "-f",
                "matroska",
                "source",
            ])
            .current_dir(dir.path())
            .status()
            .unwrap()
            .success()
    );
    let result = extract(&path, "demo.mkv");
    assert!(
        result
            .text
            .contains("Captions 00:00:00,000 --> 00:00:01,500 | Find every delivery."),
        "{result:?}"
    );
    assert!(
        result
            .text
            .contains("Sampled frames | 00:00:00.000, 00:00:01.000"),
        "{result:?}"
    );
    let frames = images(&path, "demo.mkv");
    assert_eq!(frames.len(), 2);
    assert!(
        frames
            .iter()
            .all(|f| f.len() <= MAX_JPEG && f.starts_with(&[255, 216]))
    );
    fs::write(&path, &frames[0]).unwrap();
    assert_eq!(images(&path, "picture.jpg").len(), 1);
}

#[test]
fn pdf_keeps_page_numbers_and_returns_page_previews() {
    if !["python3", "gs"].into_iter().all(installed) {
        return;
    }
    let dir = private_dir().unwrap();
    let path = dir.path().join("source");
    assert!(Command::new("gs").args([
        "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE", "-sDEVICE=pdfwrite", "-sOutputFile=source", "-c",
        "/Helvetica 16 selectfont 100 600 moveto (Find orders) show showpage 100 600 moveto (Ship orders) show showpage",
    ]).current_dir(dir.path()).status().unwrap().success());
    let result = extract(&path, "brief.pdf");
    assert!(result.text.contains("Page 1 | Find orders"), "{result:?}");
    assert!(result.text.contains("Page 2 | Ship orders"), "{result:?}");
    assert_eq!(images(&path, "brief.pdf").len(), 2);
}

#[test]
fn speech_uses_a_local_model_only_and_preserves_times() {
    if !installed("python3") {
        return;
    }
    let dir = private_dir().unwrap();
    let path = dir.path().join("source");
    let model = dir.path().join("model with spaces.bin");
    fs::write(&path, "fixture recording").unwrap();
    fs::write(&model, "fixture model").unwrap();
    // Exercise the helper against local stand-ins without changing the test
    // process's PATH or loading a model from the machine running the tests.
    for (name, script) in [
        (
            "ffprobe",
            r#"echo '{"streams":[{"codec_type":"audio"}],"format":{"duration":"21"}}'"#,
        ),
        ("ffmpeg", "echo sound > speech.wav"),
        (
            "whisper-cli",
            r#"[ "$1" = -m ] && [ -f "$2" ] && [ -f speech.wav ] || exit 1
printf '1\n00:00:02,000 --> 00:00:05,000\nTrack my order.\n' > speech.srt"#,
        ),
    ] {
        let file = dir.path().join(name);
        fs::write(&file, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let python = Command::new("python3")
        .args(["-I", "-S", "-c", "import sys;print(sys.executable)"])
        .output()
        .unwrap();
    let run = |model: &Path| {
        let scratch = private_dir().unwrap();
        let output = Command::new(String::from_utf8_lossy(&python.stdout).trim())
            .current_dir(scratch.path())
            .env_clear()
            .env("PATH", dir.path())
            .args(["-I", "-S", "-c", READER, "audio"])
            .arg(&path)
            .arg("read")
            .arg(model)
            .output()
            .unwrap();
        assert!(output.status.success());
        serde_json::from_slice::<Extraction>(&output.stdout).unwrap()
    };
    let result = run(Path::new(""));
    assert!(result.text.is_empty());
    assert!(
        result
            .warning
            .unwrap()
            .contains("Speech was not transcribed")
    );
    let result = run(&model);
    assert_eq!(
        result.text,
        "Machine transcript 00:00:02,000 --> 00:00:05,000 | Track my order.\n"
    );
}
