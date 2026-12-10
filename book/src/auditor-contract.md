# The Perishables Auditor Contract

`anchorwatch-core` consumes trust checks through a locked, one-way `Auditor` trait (`crates/anchorwatch-core/src/auditor.rs`) backed by `perishables-core = "0.3.0"` and `perishables = "0.3.0"` (`crates/anchorwatch-core/src/perishables.rs`).

## Four core calls + optional attestation

| Call | What `perishables-core` evaluates |
| --- | --- |
| `check_currency` | Recomputes trust tier (`unverified`, `machine-confirmed`, `human-reviewed`) strictly from well-formed `verified[]` events at or after `generated.at`. |
| `check_supersession` | Walks `superseded_by` links for dangling targets, cycles, and non-deprecated concepts carrying `superseded_by`. |
| `check_freshness` | Compares `stale_after` against the pinned `--as-of` clock and flags malformed dates (`UNPARSEABLE_STALE_AFTER`). |
| `check_provenance` | Resolves `[^id]` footnote citations against `sources`, checks in-bundle source existence, and compares SHA-256 digests (`SOURCE_DRIFT`). |

## Safe attestation (`--attest`)

Re-execution of `Attested Computation` concepts is **off by default**. Unattended cron or CI passes should not spawn Python interpreters without explicit operator opt-in (`--attest`). When an unattested concept carries a `claimed_result` and `--attest` is not passed, `anchorwatch` explicitly records `coverage.attestation = false` in the pass report notes so an incomplete check never reads as a clean attestation.

When `--attest` is enabled on native targets, `perishables::execute` pre-screens Python blocks via an AST allowlist and executes under `ExecConfig::default()` inside an isolated scratch directory.
