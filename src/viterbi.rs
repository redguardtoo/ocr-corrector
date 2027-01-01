use crate::language_model::LanguageModel;

pub(crate) fn decode(
    candidates: &[Vec<char>],
    original: &[char],
    language_model: &LanguageModel,
    change_penalty: f64,
) -> (Vec<char>, f64) {
    if candidates.is_empty() {
        return (Vec::new(), 0.0);
    }

    let mut scores: Vec<f64> = candidates[0]
        .iter()
        .map(|candidate| {
            if *candidate == original[0] {
                0.0
            } else {
                -change_penalty
            }
        })
        .collect();

    let mut backpointers: Vec<Vec<usize>> = Vec::with_capacity(candidates.len());

    for position in 1..candidates.len() {
        let mut next_scores = vec![f64::NEG_INFINITY; candidates[position].len()];
        let mut previous_indices = vec![0; candidates[position].len()];

        for (current_index, current) in candidates[position].iter().enumerate() {
            let change_cost = if *current == original[position] {
                0.0
            } else {
                change_penalty
            };

            for (previous_index, previous) in candidates[position - 1].iter().enumerate() {
                let score = scores[previous_index]
                    + language_model.log_probability(*previous, *current)
                    - change_cost;

                if score > next_scores[current_index] {
                    next_scores[current_index] = score;
                    previous_indices[current_index] = previous_index;
                }
            }
        }

        scores = next_scores;
        backpointers.push(previous_indices);
    }

    let mut best_index = scores
        .iter()
        .enumerate()
        .max_by(|left, right| left.1.total_cmp(right.1))
        .map(|(index, _)| index)
        .unwrap_or(0);

    let best_score = scores[best_index];
    let mut output = vec![' '; candidates.len()];
    output[candidates.len() - 1] = candidates[candidates.len() - 1][best_index];

    for position in (1..candidates.len()).rev() {
        best_index = backpointers[position - 1][best_index];
        output[position - 1] = candidates[position - 1][best_index];
    }

    (output, best_score)
}
