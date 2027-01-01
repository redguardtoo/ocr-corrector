use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;

#[derive(Debug)]
pub enum ModelError {
    Json(serde_json::Error),
    InvalidUnigram(String),
    InvalidBigram(String),
    InvalidConfusion(String),
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => write!(f, "invalid JSON data: {error}"),
            Self::InvalidUnigram(key) => {
                write!(
                    f,
                    "unigram key must contain exactly one Unicode character: {key:?}"
                )
            }
            Self::InvalidBigram(key) => {
                write!(
                    f,
                    "bigram key must contain exactly two Unicode characters: {key:?}"
                )
            }
            Self::InvalidConfusion(key) => {
                write!(
                    f,
                    "confusion key or candidate must contain exactly one Unicode character: {key:?}"
                )
            }
        }
    }
}

impl std::error::Error for ModelError {}

impl From<serde_json::Error> for ModelError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModelData {
    pub unigram: HashMap<String, u64>,
    pub bigram: HashMap<String, u64>,
    pub confusion: HashMap<String, Vec<String>>,
}

impl ModelData {
    pub fn from_json(
        unigram_json: &str,
        bigram_json: &str,
        confusion_json: &str,
    ) -> Result<Self, ModelError> {
        let unigram: HashMap<String, u64> = serde_json::from_str(unigram_json)?;
        let bigram: HashMap<String, u64> = serde_json::from_str(bigram_json)?;
        let confusion: HashMap<String, Vec<String>> = serde_json::from_str(confusion_json)?;

        for key in unigram.keys() {
            if key.chars().count() != 1 {
                return Err(ModelError::InvalidUnigram(key.clone()));
            }
        }

        for key in bigram.keys() {
            if key.chars().count() != 2 {
                return Err(ModelError::InvalidBigram(key.clone()));
            }
        }

        for (key, values) in &confusion {
            if key.chars().count() != 1 || values.iter().any(|value| value.chars().count() != 1) {
                return Err(ModelError::InvalidConfusion(key.clone()));
            }
        }

        Ok(Self {
            unigram,
            bigram,
            confusion,
        })
    }

    pub fn load_dir(path: impl AsRef<std::path::Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.as_ref();
        let unigram = std::fs::read_to_string(path.join("zh-unigram.json"))?;
        let bigram = std::fs::read_to_string(path.join("zh-bigram.json"))?;
        let confusion = std::fs::read_to_string(path.join("zh-confusion.json"))?;
        Ok(Self::from_json(&unigram, &bigram, &confusion)?)
    }
}
