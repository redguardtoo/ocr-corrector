use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::gb2312;
use crate::text::han_runs;

pub const UNIGRAM: &str = "zh-unigram.json";
pub const BIGRAM: &str = "zh-bigram.json";

#[derive(Default)]
pub struct Counts {
    unigram: HashMap<char, u64>,
    bigram: HashMap<(char, char), u64>,
}

impl Counts {
    pub fn add_text(&mut self, text: &str) {
        for run in han_runs(text) {
            let characters: Vec<char> = run.chars().collect();
            for character in &characters {
                *self.unigram.entry(*character).or_insert(0) += 1;
            }
            for pair in characters.windows(2) {
                *self.bigram.entry((pair[0], pair[1])).or_insert(0) += 1;
            }
        }
    }

    pub fn apply_charset(&mut self) {
        let allowed = gb2312::allowed_set();
        self.unigram
            .retain(|character, _| allowed.contains(character));
        self.bigram
            .retain(|(first, second), _| allowed.contains(first) && allowed.contains(second));
    }

    pub fn align_bigram_to_unigram(&mut self) {
        let known: HashSet<char> = self.unigram.keys().copied().collect();
        self.bigram
            .retain(|(first, second), _| known.contains(first) && known.contains(second));
    }

    pub fn unigram_len(&self) -> usize {
        self.unigram.len()
    }

    pub fn bigram_len(&self) -> usize {
        self.bigram.len()
    }

    pub fn unigram_mass(&self) -> u64 {
        self.unigram.values().sum()
    }

    pub fn bigram_mass(&self) -> u64 {
        self.bigram.values().sum()
    }

    pub fn write(&self, directory: &Path) -> std::io::Result<[PathBuf; 2]> {
        let unigram: BTreeMap<char, u64> = self.unigram.iter().map(|(c, n)| (*c, *n)).collect();
        let bigram: BTreeMap<(char, char), u64> =
            self.bigram.iter().map(|(pair, n)| (*pair, *n)).collect();

        let unigram_path = directory.join(UNIGRAM);
        let bigram_path = directory.join(BIGRAM);
        std::fs::write(
            &unigram_path,
            render(unigram.iter().map(|(c, n)| (c.to_string(), *n))),
        )?;
        std::fs::write(
            &bigram_path,
            render(bigram.iter().map(|((a, b), n)| (format!("{a}{b}"), *n))),
        )?;
        Ok([unigram_path, bigram_path])
    }
}

pub fn render(entries: impl Iterator<Item = (String, u64)>) -> String {
    let mut output = String::from("{");
    let mut first = true;
    for (key, count) in entries {
        if first {
            output.push('\n');
            first = false;
        } else {
            output.push_str(",\n");
        }
        let _ = write!(output, "  \"{key}\": {count}");
    }
    if first {
        output.push_str("}\n");
    } else {
        output.push_str("\n}\n");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_runs_without_crossing_punctuation() {
        let mut counts = Counts::default();
        counts.add_text("放盐，加水");
        assert_eq!(counts.unigram_len(), 4);
        assert_eq!(counts.bigram_len(), 2);
        assert!(counts.bigram.contains_key(&('放', '盐')));
        assert!(counts.bigram.contains_key(&('加', '水')));
        assert!(!counts.bigram.contains_key(&('盐', '加')));
    }

    #[test]
    fn renders_sorted_json_without_trailing_comma() {
        let entries = vec![("水".to_owned(), 1), ("盐".to_owned(), 2)];
        assert_eq!(
            render(entries.into_iter()),
            "{\n  \"水\": 1,\n  \"盐\": 2\n}\n"
        );
        assert_eq!(render(std::iter::empty()), "{}\n");
    }

    #[test]
    fn alignment_drops_pairs_with_unknown_characters() {
        let mut counts = Counts::default();
        counts.add_text("放盐加水");
        counts.unigram.remove(&'盐');
        counts.align_bigram_to_unigram();
        assert_eq!(counts.bigram_len(), 1);
        assert!(counts.bigram.contains_key(&('加', '水')));
    }
}
