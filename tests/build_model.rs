use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::Compression;
use flate2::write::DeflateEncoder;

const BIN: &str = env!("CARGO_BIN_EXE_ocr-build-model");

fn crc32(data: &[u8]) -> u32 {
    let mut value = 0xFFFF_FFFFu32;
    for byte in data {
        value ^= u32::from(*byte);
        for _ in 0..8 {
            let mask = (value & 1).wrapping_neg();
            value = (value >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !value
}

fn compress(data: &[u8], deflate: bool) -> Vec<u8> {
    if !deflate {
        return data.to_vec();
    }
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data).expect("compress");
    encoder.finish().expect("finish")
}

fn zip(entries: &[(&str, &str, bool)]) -> Vec<u8> {
    let mut local = Vec::new();
    let mut central = Vec::new();

    for (name, content, deflate) in entries {
        let offset = local.len() as u32;
        let payload = compress(content.as_bytes(), *deflate);
        let method: u16 = if *deflate { 8 } else { 0 };
        let crc = crc32(content.as_bytes());

        local.extend_from_slice(b"PK\x03\x04");
        local.extend_from_slice(&20u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&method.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(&crc.to_le_bytes());
        local.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        local.extend_from_slice(&(content.len() as u32).to_le_bytes());
        local.extend_from_slice(&(name.len() as u16).to_le_bytes());
        local.extend_from_slice(&0u16.to_le_bytes());
        local.extend_from_slice(name.as_bytes());
        local.extend_from_slice(&payload);

        central.extend_from_slice(b"PK\x01\x02");
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&(content.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes());
        central.extend_from_slice(&0u32.to_le_bytes());
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name.as_bytes());
    }

    let directory_offset = local.len() as u32;
    let mut archive = local;
    archive.extend_from_slice(&central);
    archive.extend_from_slice(b"PK\x05\x06");
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    archive.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    archive.extend_from_slice(&(central.len() as u32).to_le_bytes());
    archive.extend_from_slice(&directory_offset.to_le_bytes());
    archive.extend_from_slice(&0u16.to_le_bytes());
    archive
}

fn container(opf: &str) -> String {
    format!(
        "<?xml version=\"1.0\"?><container><rootfiles><rootfile full-path=\"{opf}\"/></rootfiles></container>"
    )
}

fn package(documents: &[(&str, &str)]) -> String {
    let mut manifest = String::new();
    let mut spine = String::new();
    for (index, (href, _)) in documents.iter().enumerate() {
        manifest.push_str(&format!(
            "<item id=\"id{index}\" href=\"{href}\" media-type=\"application/xhtml+xml\"/>"
        ));
        spine.push_str(&format!("<itemref idref=\"id{index}\"/>"));
    }
    format!(
        "<?xml version=\"1.0\"?><package><manifest>{manifest}</manifest><spine>{spine}</spine></package>"
    )
}

fn epub(documents: &[(&str, &str)]) -> Vec<u8> {
    let mut entries: Vec<(String, String, bool)> = Vec::new();
    entries.push((
        "META-INF/container.xml".to_owned(),
        container("OEBPS/content.opf"),
        true,
    ));
    entries.push(("OEBPS/content.opf".to_owned(), package(documents), true));
    for (href, body) in documents {
        entries.push((
            format!("OEBPS/{href}"),
            format!("<html><head><title>t</title></head><body>{body}</body></html>"),
            false,
        ));
    }
    let refs: Vec<(&str, &str, bool)> = entries
        .iter()
        .map(|(name, content, deflate)| (name.as_str(), content.as_str(), *deflate))
        .collect();
    zip(&refs)
}

struct Workspace {
    root: PathBuf,
}

impl Workspace {
    fn new(name: &str) -> Self {
        let root =
            std::env::temp_dir().join(format!("ocr-build-model-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("workspace");
        Self { root }
    }

    fn book(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.root.join(name);
        std::fs::write(&path, bytes).expect("write epub");
        path
    }

    fn out(&self) -> PathBuf {
        self.root.join("out")
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn run(books: &[PathBuf], out: &Path, raw: bool) -> (bool, String, String) {
    let mut command = Command::new(BIN);
    command.arg("--out").arg(out);
    if raw {
        command.arg("--raw");
    }
    for book in books {
        command.arg(book);
    }
    let output = command.output().expect("run builder");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn read_json(path: &Path) -> std::collections::BTreeMap<String, u64> {
    let text = std::fs::read_to_string(path).expect("read model");
    serde_json::from_str(&text).expect("valid json")
}

#[test]
fn builds_model_and_skips_cover_documents() {
    let workspace = Workspace::new("basic");
    let book = workspace.book(
        "book.epub",
        &epub(&[
            ("cover1.html", "<p>封面封面</p>"),
            ("ch1.html", "<p>放盐加水</p>"),
            ("ch2.html", "<p>放糖</p>"),
        ]),
    );

    let (ok, stdout, stderr) = run(&[book], &workspace.out(), false);
    assert!(ok, "builder failed: {stderr}");
    assert!(stdout.contains("\"documents\": 2"), "{stdout}");

    let unigram = read_json(&workspace.out().join("zh-unigram.json"));
    assert_eq!(unigram.get("放"), Some(&2));
    assert_eq!(unigram.get("盐"), Some(&1));
    assert_eq!(unigram.get("糖"), Some(&1));
    assert_eq!(unigram.get("封"), None);

    let bigram = read_json(&workspace.out().join("zh-bigram.json"));
    assert_eq!(bigram.get("放盐"), Some(&1));
    assert_eq!(bigram.get("盐加"), Some(&1));
    assert_eq!(bigram.get("加水"), Some(&1));
    assert_eq!(bigram.get("放糖"), Some(&1));
    assert_eq!(bigram.len(), 4);
}

#[test]
fn drops_characters_outside_the_simplified_charset() {
    let workspace = Workspace::new("charset");
    let book = workspace.book("book.epub", &epub(&[("ch1.html", "<p>放盐加水鹽</p>")]));

    let (ok, _, stderr) = run(std::slice::from_ref(&book), &workspace.out(), false);
    assert!(ok, "builder failed: {stderr}");

    let unigram = read_json(&workspace.out().join("zh-unigram.json"));
    assert_eq!(unigram.get("鹽"), None);
    assert_eq!(unigram.get("盐"), Some(&1));

    let bigram = read_json(&workspace.out().join("zh-bigram.json"));
    assert!(bigram.keys().all(|key| !key.contains('鹽')));

    let raw_out = workspace.root.join("raw");
    let (ok, _, stderr) = run(&[book], &raw_out, true);
    assert!(ok, "raw builder failed: {stderr}");
    let raw = read_json(&raw_out.join("zh-unigram.json"));
    assert_eq!(raw.get("鹽"), Some(&1));
}

#[test]
fn merges_multiple_books() {
    let workspace = Workspace::new("merge");
    let first = workspace.book("a.epub", &epub(&[("ch1.html", "<p>放盐</p>")]));
    let second = workspace.book("b.epub", &epub(&[("ch1.html", "<p>放盐</p>")]));

    let (ok, stdout, stderr) = run(&[first, second], &workspace.out(), false);
    assert!(ok, "builder failed: {stderr}");
    assert!(stdout.contains("\"books\": 2"), "{stdout}");

    let unigram = read_json(&workspace.out().join("zh-unigram.json"));
    assert_eq!(unigram.get("放"), Some(&2));
    assert_eq!(unigram.get("盐"), Some(&2));
}

#[test]
fn rejects_encrypted_epubs() {
    let workspace = Workspace::new("encrypted");
    let bytes = zip(&[
        (
            "META-INF/container.xml",
            &container("OEBPS/content.opf"),
            true,
        ),
        ("META-INF/encryption.xml", "<encrypted/>", true),
        ("OEBPS/content.opf", &package(&[("ch1.html", "")]), true),
        ("OEBPS/ch1.html", "<p>放盐</p>", false),
    ]);
    let book = workspace.book("book.epub", &bytes);

    let (ok, _, stderr) = run(&[book], &workspace.out(), false);
    assert!(!ok);
    assert!(stderr.contains("encrypted"), "{stderr}");
}

#[test]
fn skips_non_linear_spine_items() -> Result<(), Box<dyn std::error::Error>> {
    let workspace = Workspace::new("linear");
    let opf = "<?xml version=\"1.0\"?><package><manifest>\
        <item id=\"a\" href=\"ch1.html\" media-type=\"application/xhtml+xml\"/>\
        <item id=\"b\" href=\"ch2.html\" media-type=\"application/xhtml+xml\"/>\
        </manifest><spine><itemref idref=\"a\"/><itemref idref=\"b\" linear=\"no\"/></spine></package>";
    let bytes = zip(&[
        (
            "META-INF/container.xml",
            &container("OEBPS/content.opf"),
            true,
        ),
        ("OEBPS/content.opf", opf, true),
        ("OEBPS/ch1.html", "<p>放盐</p>", false),
        ("OEBPS/ch2.html", "<p>加水</p>", false),
    ]);
    let book = workspace.book("book.epub", &bytes);

    let (ok, _, stderr) = run(&[book], &workspace.out(), false);
    assert!(ok, "builder failed: {stderr}");

    let unigram = read_json(&workspace.out().join("zh-unigram.json"));
    assert_eq!(unigram.get("放"), Some(&1));
    assert_eq!(unigram.get("加"), None);
    Ok(())
}

#[test]
fn fails_without_input_files() {
    let output = Command::new(BIN).output().expect("run builder");
    assert!(!output.status.success());
}
