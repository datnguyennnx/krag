# Krag

A fast CLI tool that crawls documentation sites via sitemap.xml, extracts main content from HTML pages, converts to Markdown with YAML frontmatter, and organizes output in a structured directory tree. Built for creating AI agent knowledge bases.

## Features

- Fetches URLs from sitemap.xml
- Extracts main content from HTML using smart selectors
- Converts HTML to Markdown with frontmatter metadata
- Auto-detects entity types and sections from URL patterns
- Concurrent crawling with configurable parallelism
- Generates index files for AI agent queries

## Requirements

- Rust 1.70+
- cargo

## Installation

```bash
cargo build --release
```

Or install directly:

```bash
cargo install --path .
```

## Usage

```bash
krag --sitemap-url https://example.com/sitemap.xml
```

### Options

| Flag | Description | Default |
|------|-------------|---------|
| `--sitemap-url` | URL to sitemap.xml (required) | - |
| `--output-dir` | Output directory | `./output` |
| `--max-concurrent` | Max concurrent requests | `100` |
| `--user-agent` | User-Agent header | `Mozilla/5.0 (compatible; KragBot/1.0)` |

### Examples

```bash
# Crawl a documentation site
krag --sitemap-url https://tradingview.github.io.lightweight-charts/api/sitemap.xml

# Custom output directory
krag --sitemap-url https://docs.example.com/sitemap.xml --output-dir ./docs

# Adjust concurrency (lower if getting rate limited)
krag --sitemap-url https://docs.example.com/sitemap.xml --max-concurrent 50
```

## Output Structure

```
output/
├── _index/
│   └── entities.tsv         # Entity index for AI agents
├── section-name/
│   ├── entity-name.md       # Markdown files with frontmatter
│   └── ...
└── ...
```

Each Markdown file includes YAML frontmatter:

```yaml
---
title: ISeriesApi
entity: ISeriesApi
entity_type: interface
source_url: https://example.com/api/interfaces/ISeriesApi.html
doc_version: v4
path_from_url: /api/interfaces/ISeriesApi.html
section_group: interfaces
aliases:
  - ISeriesApi
tags:
  - api
  - interface
grep_hints:
  - ISeriesApi interface
last_normalized_by: agent-heuristic
---
```