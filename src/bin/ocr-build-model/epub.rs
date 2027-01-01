use std::fmt;

use crate::zip::{self, Archive, ZipError};

const CONTAINER: &str = "META-INF/container.xml";
const SKIP_NAME_PARTS: [&str; 7] = [
    "cover",
    "toc",
    "nav",
    "copyright",
    "titlepage",
    "colophon",
    "contents",
];

#[derive(Debug)]
pub enum EpubError {
    Zip(ZipError),
    Missing(String),
    Malformed(String),
}

impl fmt::Display for EpubError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(error) => write!(f, "{error}"),
            Self::Missing(item) => write!(f, "missing epub item: {item}"),
            Self::Malformed(reason) => write!(f, "malformed epub: {reason}"),
        }
    }
}

impl std::error::Error for EpubError {}

impl From<ZipError> for EpubError {
    fn from(error: ZipError) -> Self {
        Self::Zip(error)
    }
}

struct Item {
    id: String,
    href: String,
    media_type: String,
    properties: String,
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut search = 0;
    while let Some(position) = tag[search..].find(name) {
        let start = search + position;
        let before_ok = start == 0
            || tag[..start]
                .chars()
                .next_back()
                .is_some_and(|character| character.is_whitespace() || character == '<');
        let after = &tag[start + name.len()..];
        let after_trimmed = after.trim_start();
        if before_ok && after_trimmed.starts_with('=') {
            let value = after_trimmed[1..].trim_start();
            let quote = value.chars().next()?;
            if quote == '"' || quote == '\'' {
                let rest = &value[quote.len_utf8()..];
                let end = rest.find(quote)?;
                return Some(rest[..end].to_owned());
            }
        }
        search = start + name.len();
    }
    None
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or("");
            if let Ok(byte) = u8::from_str_radix(hex, 16) {
                output.push(byte);
                index += 3;
                continue;
            }
        }
        output.push(bytes[index]);
        index += 1;
    }
    String::from_utf8(output).unwrap_or_else(|_| value.to_owned())
}

fn resolve(base: &str, href: &str) -> String {
    let href = percent_decode(href);
    if href.starts_with('/') {
        return href.trim_start_matches('/').to_owned();
    }
    let directory = match base.rfind('/') {
        Some(position) => &base[..position],
        None => "",
    };
    let mut parts: Vec<&str> = directory
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    for part in href.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn should_skip(name: &str, item: &Item, linear: bool) -> bool {
    if !linear {
        return true;
    }
    let media = item.media_type.to_ascii_lowercase();
    if !(media.contains("xhtml") || media.contains("html")) {
        return true;
    }
    if item
        .properties
        .split_whitespace()
        .any(|value| value == "nav")
    {
        return true;
    }
    let lowered = name.to_ascii_lowercase();
    let file = lowered.rsplit('/').next().unwrap_or(&lowered);
    SKIP_NAME_PARTS
        .iter()
        .any(|part| file.contains(part) || lowered.contains(&format!("/{part}")))
}

pub struct Document {
    pub text: String,
}

pub fn documents(bytes: &[u8]) -> Result<Vec<Document>, EpubError> {
    let archive = zip::open(bytes)?;
    if archive.has("META-INF/encryption.xml") {
        return Err(EpubError::Malformed(
            "encrypted epub is not supported".to_owned(),
        ));
    }
    let container = read_text(&archive, CONTAINER)?;
    let opf_path = attribute(&container, "full-path")
        .ok_or_else(|| EpubError::Malformed("container.xml has no rootfile".to_owned()))?;
    let opf = read_text(&archive, &opf_path)?;

    let mut items: Vec<Item> = Vec::new();
    for tag in tags(&opf, "item") {
        let Some(href) = attribute(tag, "href") else {
            continue;
        };
        items.push(Item {
            id: attribute(tag, "id").unwrap_or_default(),
            href: resolve(&opf_path, &href),
            media_type: attribute(tag, "media-type").unwrap_or_default(),
            properties: attribute(tag, "properties").unwrap_or_default(),
        });
    }

    let mut documents = Vec::new();
    for tag in tags(&opf, "itemref") {
        let Some(idref) = attribute(tag, "idref") else {
            continue;
        };
        let linear = attribute(tag, "linear").is_none_or(|value| value != "no");
        let Some(item) = items.iter().find(|item| item.id == idref) else {
            continue;
        };
        if should_skip(&item.href, item, linear) {
            continue;
        }
        if !archive.has(&item.href) {
            continue;
        }
        let raw = archive.read(&item.href)?;
        documents.push(Document {
            text: String::from_utf8_lossy(&raw).into_owned(),
        });
    }

    if documents.is_empty() {
        return Err(EpubError::Malformed(
            "no readable content documents in spine".to_owned(),
        ));
    }

    Ok(documents)
}

fn read_text(archive: &Archive<'_>, name: &str) -> Result<String, EpubError> {
    if !archive.has(name) {
        return Err(EpubError::Missing(name.to_owned()));
    }
    let bytes = archive.read(name)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn tags<'a>(document: &'a str, name: &str) -> Vec<&'a str> {
    let mut found = Vec::new();
    let opener = format!("<{name}");
    let mut search = 0;
    while let Some(position) = document[search..].find(&opener) {
        let start = search + position;
        let after = &document[start + opener.len()..];
        let boundary = after.chars().next().is_some_and(|character| {
            character.is_whitespace() || character == '/' || character == '>'
        });
        if boundary && let Some(end) = document[start..].find('>') {
            found.push(&document[start..start + end + 1]);
            search = start + end + 1;
            continue;
        }
        search = start + opener.len();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_attribute_values() {
        let tag = r#"<item href="a.html" id="x" media-type="application/xhtml+xml"/>"#;
        assert_eq!(attribute(tag, "href").as_deref(), Some("a.html"));
        assert_eq!(attribute(tag, "id").as_deref(), Some("x"));
        assert_eq!(attribute(tag, "missing"), None);
    }

    #[test]
    fn resolves_relative_paths() {
        assert_eq!(
            resolve("OEBPS/content.opf", "text/a.html"),
            "OEBPS/text/a.html"
        );
        assert_eq!(resolve("OEBPS/content.opf", "../a.html"), "a.html");
        assert_eq!(resolve("content.opf", "./a.html"), "a.html");
    }

    #[test]
    fn skips_cover_and_nav_documents() {
        let cover = Item {
            id: "c".to_owned(),
            href: "OEBPS/cover1.html".to_owned(),
            media_type: "application/xhtml+xml".to_owned(),
            properties: String::new(),
        };
        assert!(should_skip("OEBPS/cover1.html", &cover, true));
        assert!(!should_skip("OEBPS/text00004.html", &cover, true));
        assert!(should_skip("OEBPS/text00004.html", &cover, false));
        let nav = Item {
            properties: "nav".to_owned(),
            ..cover
        };
        assert!(should_skip("OEBPS/text00004.html", &nav, true));
    }
}
