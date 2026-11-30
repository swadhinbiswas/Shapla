.PHONY: build offline etl fmt fmt-check lint test test-all test-python check preview tape clean

build:
	cargo build --release --workspace

offline:
	cargo run --release -p shapla-app -- --offline

etl:
	cargo run --release -p shapla-etl -- --data-dir /tmp/shapla-etl --stage all

fmt:
	cargo fmt --all

fmt-check:
	cargo fmt --all -- --check

lint:
	cargo clippy --workspace --all-targets --all-features -- -D warnings

test:
	cargo test --workspace

test-all:
	cargo test --workspace --all-features

test-python:
	cargo build -q --release -p shapla-quant
	python3 -m unittest discover -s bdquant/tests -v
	python3 bdq-data/verify.py

check: fmt-check lint test-all build test-python

# Regenerate the checked-in text preview of the Command Center.
preview:
	cargo run -q -p shapla-app --example snapshot > assets/shapla-preview.txt

# Requires VHS: https://github.com/charmbracelet/vhs
tape:
	./packaging/render-gif.sh

clean:
	cargo clean
