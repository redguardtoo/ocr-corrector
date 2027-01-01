pub fn is_han(character: char) -> bool {
    matches!(
        character as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0x20000..=0x2EBEF | 0x30000..=0x323AF
    )
}

fn decode_entity(entity: &str) -> Option<char> {
    if let Some(hex) = entity
        .strip_prefix("#x")
        .or_else(|| entity.strip_prefix("#X"))
    {
        return u32::from_str_radix(hex, 16).ok().and_then(char::from_u32);
    }
    if let Some(decimal) = entity.strip_prefix('#') {
        return decimal.parse::<u32>().ok().and_then(char::from_u32);
    }
    let character = match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "middot" => '·',
        "deg" => '°',
        _ => return None,
    };
    Some(character)
}

pub fn document_text(markup: &str) -> String {
    let mut output = String::with_capacity(markup.len() / 2);
    let mut chars = markup.chars().peekable();

    while let Some(character) = chars.next() {
        match character {
            '<' => {
                let mut closing = String::new();
                for next in chars.by_ref() {
                    if next == '>' {
                        break;
                    }
                    if closing.len() < 16 {
                        closing.push(next.to_ascii_lowercase());
                    }
                }
                let skipped = ["script", "style", "head"]
                    .iter()
                    .any(|tag| closing.starts_with(tag) && !closing.starts_with('/'));
                if skipped {
                    let end = format!("</{}", closing.split_whitespace().next().unwrap_or(""));
                    let mut tail = String::new();
                    let mut closed = false;
                    for next in chars.by_ref() {
                        if closed {
                            if next == '>' {
                                break;
                            }
                            continue;
                        }
                        tail.push(next.to_ascii_lowercase());
                        if tail.ends_with(&end) {
                            closed = true;
                            tail.clear();
                        } else if tail.len() > 8 {
                            tail.remove(0);
                        }
                    }
                }
                output.push(' ');
            }
            '&' => {
                let mut entity = String::new();
                let mut terminated = false;
                for next in chars.by_ref() {
                    if next == ';' {
                        terminated = true;
                        break;
                    }
                    if entity.len() >= 10 || next == '&' {
                        break;
                    }
                    entity.push(next);
                }
                if terminated {
                    if let Some(decoded) = decode_entity(&entity) {
                        output.push(decoded);
                    }
                } else {
                    output.push(' ');
                }
            }
            '\n' | '\r' | '\t' => output.push(' '),
            _ => output.push(character),
        }
    }

    output
}

pub fn han_runs(text: &str) -> impl Iterator<Item = &str> {
    let mut start = None;
    let mut runs = Vec::new();
    for (offset, character) in text.char_indices() {
        if is_han(character) {
            if start.is_none() {
                start = Some(offset);
            }
        } else if let Some(begin) = start.take() {
            runs.push(&text[begin..offset]);
        }
    }
    if let Some(begin) = start {
        runs.push(&text[begin..]);
    }
    runs.into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_tags_and_keeps_han_text() {
        let text = document_text("<p>放盐</p><p>加水</p>");
        let runs: Vec<&str> = han_runs(&text).collect();
        assert_eq!(runs, vec!["放盐", "加水"]);
    }

    #[test]
    fn removes_script_and_style_bodies() {
        let styled = document_text("<style>body{color:red}</style>放盐");
        assert_eq!(han_runs(&styled).collect::<Vec<&str>>(), vec!["放盐"]);
        let scripted = document_text("<script>var a=1</script>加水");
        assert_eq!(han_runs(&scripted).collect::<Vec<&str>>(), vec!["加水"]);
    }

    #[test]
    fn decodes_named_and_numeric_entities() {
        assert_eq!(document_text("放&#30416;"), "放盐");
        assert_eq!(document_text("放&#x76D0;"), "放盐");
        assert_eq!(document_text("a&amp;b"), "a&b");
        assert_eq!(document_text("a&unknown;b"), "ab");
    }

    #[test]
    fn splits_runs_at_punctuation_and_ascii() {
        let runs: Vec<&str> = han_runs("放盐，加水abc放糖").collect();
        assert_eq!(runs, vec!["放盐", "加水", "放糖"]);
    }

    #[test]
    fn recognises_extension_b_han() {
        assert!(is_han('𠀀'));
        assert!(!is_han('，'));
    }
}
