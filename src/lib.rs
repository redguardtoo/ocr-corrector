mod candidate;
mod corrector;
mod language_model;
mod model;
mod viterbi;

pub use corrector::{Correction, CorrectionChange, Corrector, CorrectorConfig};
pub use model::{ModelData, ModelError};

#[cfg(target_arch = "wasm32")]
mod wasm {
    use wasm_bindgen::prelude::*;

    use crate::{Corrector, CorrectorConfig, ModelData};

    #[wasm_bindgen]
    pub struct WasmCorrector {
        inner: Corrector,
    }

    #[wasm_bindgen]
    impl WasmCorrector {
        #[wasm_bindgen(constructor)]
        pub fn new(
            unigram_json: &str,
            bigram_json: &str,
            confusion_json: &str,
        ) -> Result<WasmCorrector, JsValue> {
            let data = ModelData::from_json(unigram_json, bigram_json, confusion_json)
                .map_err(|error| JsValue::from_str(&error.to_string()))?;
            Ok(Self {
                inner: Corrector::new(data, CorrectorConfig::default()),
            })
        }

        pub fn correct(&self, text: &str) -> Result<String, JsValue> {
            let result = self.inner.correct(text);
            serde_json::to_string(&result).map_err(|error| JsValue::from_str(&error.to_string()))
        }
    }
}
