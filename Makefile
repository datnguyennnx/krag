.PHONY: build run clean test install help

help:
	@echo "Krag - Documentation crawler for AI agent knowledge bases"
	@echo ""
	@echo "Available targets:"
	@echo "  build          Build the project in debug mode"
	@echo "  build-release  Build the project in release mode"
	@echo "  run            Run with example sitemap (edit main.rs to change)"
	@echo "  clean          Remove build artifacts"
	@echo "  test           Run tests"
	@echo "  install        Install binary to ~/.cargo/bin"
	@echo ""
	@echo "Usage:"
	@echo "  make build"
	@echo "  ./target/debug/krag --sitemap-url https://example.com/sitemap.xml"

build:
	cargo build

build-release:
	cargo build --release

clean:
	cargo clean

test:
	cargo test

install:
	cargo install --path .
