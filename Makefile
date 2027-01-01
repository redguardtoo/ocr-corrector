CARGO ?= cargo
WASM_PACK ?= wasm-pack
DATA_DIR ?= data/zh
TEXT ?=
EPUB ?=

.PHONY: build release test run model wasm fmt check clean

build:
	$(CARGO) build

release:
	$(CARGO) build --release

test:
	$(CARGO) test

run:
	$(CARGO) run --bin ocr-correct -- --data-dir $(DATA_DIR) "$(TEXT)"

model:
	$(CARGO) run --release --bin ocr-build-model -- --out $(DATA_DIR) $(EPUB)

wasm:
	$(WASM_PACK) build --target web --release

fmt:
	$(CARGO) fmt --all

check:
	$(CARGO) check --all-targets

clean:
	$(CARGO) clean
	rm -rf pkg
