# OCR Corrector

A lightweight Chinese OCR text correction engine designed for recipe text.

Built with Rust, it provides a shared correction engine for Linux command-line applications and WebAssembly (WASM).

## Features

- Character-level OCR confusion candidates.
- Character-level Bigram language model.
- Viterbi dynamic programming.
- Conservative correction to reduce false modifications.
- Unicode-aware text processing.
- No neural networks or Chinese word segmentation.

## How It Works

The correction engine combines three data sources:

1. **Confusion Set** — generates possible replacement characters for OCR output.
2. **Bigram Language Model** — evaluates the likelihood of adjacent character pairs.
3. **Viterbi Algorithm** — finds the highest-scoring character sequence.

The original OCR characters are always included as candidates. A correction is accepted only when its score improvement exceeds a configurable threshold.

## Data

Chinese recipe text language model data is in "data/zh/" as follows,
- `zh-bigram.json` (Character pair frequencies)
- `zh-confusion.json` (OCR character replacement candidates)
- `zh-unigram.json` (Individual character frequencies)

## Build

Build the command-line application & test:

```bash
make build
./target/debug/ocr-correct --data-dir data/zh --verbose "放人葱姜"
./target/debug/ocr-correct --data-dir data/zh --input data/zh/zh-recipe1.txt
```

Build an optimized CLI binary:

```bash
make release
```

Build the WebAssembly package:

```bash
make wasm
```

## Building the Language Model from EPUBs

`ocr-build-model` reads one or more EPUB books and writes `zh-unigram.json` and `zh-bigram.json`:

```bash
cargo run --release --bin ocr-build-model -- --out data/zh book1.epub book2.epub
```

or through Make:

```bash
make model EPUB="book1.epub book2.epub"
```

The builder reads documents in spine order, skips navigation, cover and copyright pages, strips markup, and counts adjacent Han characters inside each run. Output is sorted, indented, and restricted to GB2312 characters plus `焗炆粿馃`, aligned so every bigram character also appears in the unigram table. Pass `--raw` to keep every counted character instead.

The generated model contains only the unigram and bigram tables. Copy `zh-confusion.json` alongside them before running `ocr-correct`.

## Project Goals

The initial version focuses on character substitution errors in Chinese recipe text.

The following features are intentionally out of scope:

- Neural network models.
- Word segmentation.

The priority is a small, fast, deterministic, and maintainable correction engine that can run locally in both native and browser environments.

## License

This project is licensed under the [MIT License](LICENSE).
