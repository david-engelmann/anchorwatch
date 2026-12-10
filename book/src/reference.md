# Complete Reasons & Exit Code Reference

## Exit codes

| Command | `0` | `1` | `2` |
| --- | --- | --- | --- |
| `upkeep` | Pass completed (and `--fail-on` not breached) | `--fail-on` breached | Bad flags, unreadable bundle, invalid `--as-of`, or `UNSUPPORTED_OKF_VERSION` |
| `drift` | Check completed (and `--fail-on` not breached) | `--fail-on` breached | Bad flags, unreadable/invalid snapshot, or invalid `--as-of` |
| `migrate` | Bundle written and ledger gates passed | Honesty gate or load-bearing gate failed | Bad flags, overlapping/non-empty output, reconciliation gap, or `UNSUPPORTED_OKF_VERSION` |
| `queue` | Versioned queue JSON or Markdown printed | Unused | Missing/unreadable path or malformed queue JSON |

## Queue reason codes

| Reason | Default priority | Trigger |
| --- | --- | --- |
| `TIER DROP` | `0` (from human-reviewed), else `2` | Recomputed trust tier dropped below prior pass |
| `SUPERSESSION DEFECT` | `1` (dangling/cycle) / `2` | `DANGLING_SUPERSEDED_BY`, `SUPERSESSION_CYCLE`, or `SUPERSEDED_WITHOUT_DEPRECATED` |
| `PROVENANCE GAP` | `1` | `UNRESOLVED_CITATION`, `MISSING_SOURCE`, or `SOURCE_DRIFT` |
| `MALFORMED VERIFICATION` | `1` | Verification event missing `by` or parseable `at` |
| `ATTESTATION DEFECT` | `1` | Under `--attest`, `ATTESTED_RESULT_MISMATCH` or `UNATTESTED_CLAIM` |
| `DEFINITION DRIFT` | `1` (`AW-DRF-01`/`03`), `2` (`AW-DRF-02`) | Semantic definition column/relation/type mismatch vs live schema |
| `REGISTRY DRIFT` | `1` (dangling concept) / `2` | Duplicate ID, dangling concept, or dangling edge in claim registry |
| `STALE` | `1` (unparseable) / `2` | `stale_after` has passed at `--as-of` or does not parse |
| `LAPSED VERIFICATION` | `2` | Current verification count dropped to `0` after `generated.at` advanced |
| `NO REVIEW DATE` | `2` | Concept carries no `stale_after` |
| `TYPE MISSING` | `2` | Concept tracked in `.recension/state.json` lost its `type` key |
| `INDEX DRIFT` | `2` | Directory `index.md` link set disagrees with concepts present |
