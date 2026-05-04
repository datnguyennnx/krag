# Krag

A Rust CLI tool that crawls documentation sites via sitemap.xml and produces a single, deduplicated, LLM-enriched `REFERENCE.md` — designed for AI agent knowledge bases.

## Quick start

```bash
cargo run --release -- --sitemap-url https://tradingview.github.io/lightweight-charts/sitemap.xml
```

After 5–10 minutes you'll have `output/REFERENCE.md`: 320 unique entries (deduplicated from 1,618 crawled), grouped into 18 sections, with LLM-generated technical summaries.

## Install

```bash
cargo build --release
```

## How it works

```
sitemap.xml
     │
     ▼
  Parse <loc> tags ────────────────────► Vec<URL>
     │
     ▼
  Fetch each page concurrently
  Extract <title> + <meta description>
     │
     ▼
  Normalize section (strip version segments: "3.8", "5.0")
  Build dedupe key: section :: entity_type :: title
     │
     ▼
  Pick canonical URL per group:
    versionless > latest > highest numeric version
  Pick best description (fallback: longest in group)
     │
     ▼
  LLM enrichment (always on)
  ──────────────────────────────────┐
  Split into batches of 15          │
  Route: LLM7 → OVHcloud (no key)   │ 20–60 min
  Replace descriptions with         │ (depends on rate limits)
  technical 1-line summaries        │
  ──────────────────────────────────┘
     │
     ▼
  Group by section → sort → render REFERENCE.md
```

## Example: Lightweight Charts

| Metric | Before | After |
|---|---|---|
| URLs crawled | 1,618 | — |
| After dedup | — | 320 unique pages |
| Sections | version-noise (3.8, 4.0…) | 18 semantic groups |
| Lines | 1,700 | ~380 |
| Redundancy | `ColorType` × 8 versions | 1 canonical entry |

```bash
cargo run --release -- --sitemap-url https://tradingview.github.io/lightweight-charts/sitemap.xml
```

Output: `output/REFERENCE.md`

## Options

| Flag | Description | Default |
|---|---|---|
| `--sitemap-url` | URL to sitemap.xml | required |
| `--output-dir` | Output directory | `./output` |
| `--max-concurrent` | Max concurrent HTTP requests | `100` |
| `--user-agent` | User-Agent header | `KragBot/1.0` |
| `--reference-title` | Custom H1 for REFERENCE.md | inferred from domain |
| `--reference-desc` | Custom description blockquote | auto-generated |

## LLM providers

Krag uses free, no-registration providers. No API keys needed.

1. **LLM7** (`mistral-small-3.1-24b`) — ~30 RPM
2. **OVHcloud** (`gpt-oss-20b`) — ~2 RPM (fallback)

If all providers are rate-limited, original meta descriptions are kept.

## Output format

```markdown
# Tradingview Documentation for LLMs

> Auto-generated reference index from https://tradingview.github.io/lightweight-charts/sitemap.xml

## Enumerations

- [ColorType](https://…/ColorType): Enumeration of color types used in charts.
- [CrosshairMode](https://…/CrosshairMode): Enumeration of available crosshair modes.

## Functions

- [createChart()](https://…/createChart): createChart(container, options?) returns IChartApi.

## Interfaces

- [IChartApi](https://…/IChartApi): The main interface of a single chart using time for horizontal scale.
```

