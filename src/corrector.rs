use serde::Serialize;

use crate::candidate::{generate, is_cjk};
use crate::language_model::LanguageModel;
use crate::model::ModelData;
use crate::viterbi::decode;

#[derive(Debug, Clone)]
pub struct CorrectorConfig {
    pub alpha: f64,
    pub change_penalty: f64,
    pub acceptance_threshold: f64,
    pub max_candidates: usize,
}

impl Default for CorrectorConfig {
    fn default() -> Self {
        Self {
            alpha: 1.0,
            change_penalty: 3.0,
            acceptance_threshold: 2.0,
            max_candidates: 6,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct CorrectionChange {
    pub position: usize,
    pub original: String,
    pub replacement: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Correction {
    pub original: String,
    pub corrected: String,
    pub changes: Vec<CorrectionChange>,
    pub accepted: bool,
}

pub struct Corrector {
    data: ModelData,
    config: CorrectorConfig,
    language_model: LanguageModel,
}

impl Corrector {
    pub fn new(data: ModelData, config: CorrectorConfig) -> Self {
        let language_model = LanguageModel::new(&data, config.alpha);
        Self {
            data,
            config,
            language_model,
        }
    }

    pub fn correct(&self, text: &str) -> Correction {
        let mut output = String::with_capacity(text.len());
        let mut changes = Vec::new();
        let mut char_position = 0usize;

        for (line_index, line) in text.split_inclusive('\n').enumerate() {
            let has_newline = line.ends_with('\n');
            let content = line.strip_suffix('\n').unwrap_or(line);
            let (corrected_line, mut line_changes) = self.correct_line(content, char_position);
            output.push_str(&corrected_line);
            changes.append(&mut line_changes);
            char_position += content.chars().count() + usize::from(has_newline);

            if has_newline {
                output.push('\n');
            }

            let _ = line_index;
        }

        if text.is_empty() {
            output.clear();
        }

        let accepted = !changes.is_empty();
        Correction {
            original: text.to_owned(),
            corrected: output,
            changes,
            accepted,
        }
    }

    fn correct_line(&self, line: &str, base_position: usize) -> (String, Vec<CorrectionChange>) {
        let chars: Vec<char> = line.chars().collect();
        let mut output = String::with_capacity(line.len());
        let mut changes = Vec::new();
        let mut index = 0usize;

        while index < chars.len() {
            if !is_cjk(chars[index]) {
                output.push(chars[index]);
                index += 1;
                continue;
            }

            let start = index;
            while index < chars.len() && is_cjk(chars[index]) {
                index += 1;
            }

            let original = &chars[start..index];
            let candidate_sets: Vec<Vec<char>> = original
                .iter()
                .map(|character| generate(&self.data, *character, self.config.max_candidates))
                .collect();

            let (best, best_score) = decode(
                &candidate_sets,
                original,
                &self.language_model,
                self.config.change_penalty,
            );

            let original_score = self.score_original(original);
            let improvement = best_score - original_score;

            let selected = if improvement > self.config.acceptance_threshold {
                best
            } else {
                original.to_vec()
            };

            for (offset, (before, after)) in original.iter().zip(selected.iter()).enumerate() {
                output.push(*after);
                if before != after {
                    changes.push(CorrectionChange {
                        position: base_position + start + offset,
                        original: before.to_string(),
                        replacement: after.to_string(),
                    });
                }
            }
        }

        (output, changes)
    }

    fn score_original(&self, chars: &[char]) -> f64 {
        chars
            .windows(2)
            .map(|pair| self.language_model.log_probability(pair[0], pair[1]))
            .sum()
    }
}
