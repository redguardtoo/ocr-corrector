# AGENTS.md

## Project Overview

Build a lightweight OCR text correction engine for recipe text.

The engine uses:

- Character-level confusion candidates.
- A character-level Bigram language model.
- Viterbi dynamic programming.

No neural networks, word segmentation, external APIs, or Python implementation.

The same Rust core must power both the CLI and WebAssembly (WASM) interfaces.

## Technology

- Rust stable edition.
- Cargo for dependency management and builds.
- `serde` and `serde_json` for JSON data.
- `clap` for CLI arguments.
- `wasm-bindgen` for JavaScript interoperability.
- `wasm-pack` for WASM builds.
- GNU Make for common development commands.

Keep dependencies minimal.

## Project Structure

```text
.
├── Cargo.toml
├── Makefile
├── AGENTS.md
├── data/zh/
│   ├── zh-bigram.json
│   ├── zh-confusion.json
│   └── zh-unigram.json
├── src/
│   ├── lib.rs
│   ├── model.rs
│   ├── candidate.rs
│   ├── language_model.rs
│   ├── viterbi.rs
│   ├── corrector.rs
│   └── bin/
│       └── ocr-correct.rs
├── tests/
└── testdata/
```

Keep the core correction logic independent of CLI and WASM code.

## Input Data

All data files are UTF-8 JSON.

### zh-unigram.json

Maps a single Unicode character to its frequency.

### zh-bigram.json

Maps a two-character UTF-8 string to its frequency.

Each key represents exactly two Unicode characters, not two bytes.

### zh-confusion.json

Maps an OCR character to a list of possible replacement characters.

The original character must always remain a candidate.

Do not modify or regenerate the source data files.

## Correction Algorithm

### 1. Candidate Generation

- Process text as Unicode characters.
- Include the original character at every position.
- Add candidates from `zh-confusion.json`.
- Limit each position to six candidates, including the original.
- Do not perform word segmentation.
- Do not support insertion or deletion in version 1.

### 2. Language Model

Use a character-level Bigram model.

Calculate:

`P(b|a) = (C(ab) + alpha * P_uni(b)) / (C_out(a) + alpha)`

Where:

- `C(ab)` is the Bigram frequency.
- `C_out(a)` is the sum of frequencies of all Bigrams starting with `a`.
- `P_uni(b)` is the Unigram probability.
- `alpha` is a configurable smoothing parameter.

Use log probabilities for scoring.

Handle missing characters and unseen Bigrams safely.

Never assume Unigram counts are identical to Bigram context counts.

### 3. Viterbi Decoding

Use Viterbi dynamic programming to find the highest-scoring candidate sequence.

- Use `f64` for probability calculations.
- Store backpointers for path reconstruction.
- Apply a configurable penalty for changing characters.
- Preserve the original text when the improvement does not exceed a configurable threshold.

Initial experimental parameters:

- `alpha`: 1.0
- Change penalty: 3.0
- Acceptance threshold: 2.0

These are initial values, not validated optimal parameters.

### 4. Text Boundaries

- Process lines independently.
- Do not calculate Bigrams across line boundaries.
- Preserve whitespace, punctuation, digits, and Latin characters.
- Do not modify non-Chinese characters in version 1.

## Rust API

Expose a reusable correction library.

The core API should provide:

- Corrector initialization from the three JSON datasets.
- Text correction.
- Correction results containing the original text, corrected text, and modification details.
- Configurable algorithm parameters.

Avoid loading or parsing datasets for every correction request.

## CLI

Provide an `ocr-correct` executable.

Support:

- Direct text input.
- Input files.
- Output files.
- A verbose mode showing character modifications.
- A help command.
- Configurable data directory.

Example:

```bash
ocr-correct --data-dir ./data "放人葱姜"
```

Example:

```bash
ocr-correct --data-dir ./data \
  --input recipe.txt \
  --output corrected.txt
```

The CLI must use the same correction library as WASM.

## WebAssembly

Expose the correction library through `wasm-bindgen`.

Requirements:

- Target `wasm32-unknown-unknown`.
- Build with `wasm-pack`.
- Use the `web` target.
- Accept JSON datasets from JavaScript.
- Initialize the corrector once and reuse it.
- Do not depend on browser APIs in the core library.

Build command:

```bash
wasm-pack build --target web --release
```

## Makefile

Provide these targets:

- `build`: Build the CLI.
- `release`: Build the optimized CLI.
- `test`: Run all tests.
- `run`: Run the CLI.
- `wasm`: Build the WASM package.
- `clean`: Clean build artifacts.

Use Cargo and wasm-pack rather than implementing custom build logic.

## Testing

Provide tests for:

1. JSON loading and validation.
2. Unicode character handling.
3. Bigram probability calculations.
4. Unseen Bigram smoothing.
5. Candidate generation.
6. Viterbi path selection.
7. Change penalties and acceptance thresholds.
8. Text boundary handling.
9. CLI behavior.
10. WASM initialization and correction.

Use small synthetic datasets for deterministic unit tests.

Use real recipe OCR samples for integration and evaluation tests.

Track:

- Correction precision.
- Correction recall.
- Incorrect modification rate.

Prioritize correction precision over correction recall.

Never claim accuracy improvements without measured results.

## Code Quality

- Use idiomatic, safe Rust.
- Avoid `unsafe` unless strictly necessary.
- Handle malformed JSON and missing files with clear errors.
- Avoid unnecessary allocations and repeated data parsing.
- Keep the implementation simple and maintainable.
- Do not add dependencies without a clear need.
- Do not add features outside version 1 scope.
- Do not write code comments.
- Do not modify source datasets.
- Run formatting, tests, and relevant builds before completing a task.

## Version 1 Scope

Included:

- Character substitutions.
- Confusion-set candidate generation.
- Bigram language scoring.
- Viterbi decoding.
- Conservative correction decisions.
- CLI and WASM interfaces.

Excluded:

- Neural networks.
- Chinese word segmentation.
- Character insertion and deletion.
- OCR image processing.
- Automatic punctuation correction.
- Automatic number correction.
- Cloud services or external APIs.

Implement incrementally. Keep the CLI working throughout development and ensure both CLI and WASM use exactly the same correction logic.
