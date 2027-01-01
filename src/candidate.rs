use crate::model::ModelData;

pub(crate) fn is_cjk(character: char) -> bool {
    matches!(
        character as u32,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF
    )
}

pub(crate) fn generate(data: &ModelData, character: char, limit: usize) -> Vec<char> {
    let mut candidates = vec![character];

    if let Some(replacements) = data.confusion.get(&character.to_string()) {
        for replacement in replacements {
            if let Some(candidate) = replacement.chars().next() {
                if !candidates.contains(&candidate) && candidates.len() < limit {
                    candidates.push(candidate);
                }
            }
        }
    }

    candidates
}
