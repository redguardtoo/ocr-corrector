use crate::model::ModelData;
use std::collections::HashMap;

pub(crate) struct LanguageModel {
    bigram: HashMap<(char, char), u64>,
    context_counts: HashMap<char, u64>,
    unigram_probabilities: HashMap<char, f64>,
    alpha: f64,
}

impl LanguageModel {
    pub(crate) fn new(data: &ModelData, alpha: f64) -> Self {
        let mut bigram = HashMap::with_capacity(data.bigram.len());
        let mut context_counts = HashMap::new();

        for (key, count) in &data.bigram {
            let mut chars = key.chars();
            if let (Some(first), Some(second)) = (chars.next(), chars.next()) {
                bigram.insert((first, second), *count);
                *context_counts.entry(first).or_insert(0) += *count;
            }
        }

        let unigram_total: f64 = data.unigram.values().map(|count| *count as f64).sum();
        let denominator = unigram_total.max(1.0);
        let unigram_probabilities = data
            .unigram
            .iter()
            .filter_map(|(key, count)| {
                key.chars()
                    .next()
                    .map(|character| (character, *count as f64 / denominator))
            })
            .collect();

        Self {
            bigram,
            context_counts,
            unigram_probabilities,
            alpha: alpha.max(f64::EPSILON),
        }
    }

    pub(crate) fn log_probability(&self, previous: char, current: char) -> f64 {
        let pair_count = *self.bigram.get(&(previous, current)).unwrap_or(&0) as f64;
        let context_count = *self.context_counts.get(&previous).unwrap_or(&0) as f64;
        let unigram_probability = *self.unigram_probabilities.get(&current).unwrap_or(&0.0);

        let probability =
            (pair_count + self.alpha * unigram_probability) / (context_count + self.alpha);

        probability.max(f64::MIN_POSITIVE).ln()
    }
}
