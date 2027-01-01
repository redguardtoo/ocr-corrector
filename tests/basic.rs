use ocr_corrector::{Corrector, CorrectorConfig, ModelData};

fn test_data() -> ModelData {
    ModelData::from_json(
        r#"{"放":100,"人":10,"入":90,"葱":80,"姜":70}"#,
        r#"{"放人":1,"放入":90,"人葱":1,"入葱":80,"葱姜":70}"#,
        r#"{"人":["入"]}"#,
    )
    .expect("test data should be valid")
}

#[test]
fn preserves_non_cjk_text_and_newlines() {
    let corrector = Corrector::new(test_data(), CorrectorConfig::default());
    let result = corrector.correct("ABC 123\n放人葱姜\n");
    assert!(result.corrected.starts_with("ABC 123\n"));
    assert!(result.corrected.ends_with('\n'));
}

#[test]
fn accepts_valid_json_model() {
    let data = test_data();
    assert_eq!(data.unigram.len(), 5);
}
