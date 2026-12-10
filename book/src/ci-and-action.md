# CI Integration, GitHub Action & SARIF

## Composite GitHub Action

```yaml
name: Knowledge & Semantic Gate
on: [push, pull_request]
permissions:
  contents: read
  security-events: write

jobs:
  upkeep:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: david-engelmann/anchorwatch@v0.1.0
        with:
          command: upkeep
          bundle: .
          format: sarif
          fail-on: error
          sarif-file: anchorwatch.sarif
      - uses: github/codeql-action/upload-sarif@v3
        if: always()
        with:
          sarif_file: anchorwatch.sarif
```

## GitHub workflow annotations & step summary

Set `format: github` (the Action default) to emit inline `::error` / `::warning` annotations on stdout and append a Markdown summary table to `$GITHUB_STEP_SUMMARY`.

## Explicit CI failure thresholds (`--fail-on`)

By default, `anchorwatch upkeep` and `anchorwatch drift` exit `0` when the pass completes so scheduled reporting runs do not break unrelated builds unless requested. Pass `--fail-on error`, `--fail-on warning`, or `--fail-on any` in CI to fail with exit `1` when findings cross your chosen bar.
