# Why anchorwatch

This page covers the problem anchorwatch solves, why it matters now, how it works, and what it does on real runs. Every number below comes from a command shown on this page. The output each one quotes is committed in [examples/](../examples/).

## The problem

A knowledge bundle starts out correct and then drifts. Review dates pass without anyone looking. A verification that was true last quarter no longer covers the current text. One document replaces another and nobody records the replacement. The index stops matching the files it lists. None of these failures breaks a build, so nothing notices until a reader or an agent acts on a stale answer.

Semantic layer definitions drift the same way. A column a metric depends on is renamed or dropped in the warehouse, and the definition keeps pointing at it until a dashboard breaks.

## Why it matters now

Agents can now read knowledge bundles and semantic layers directly and act on what they find. The Open Knowledge Format at version 0.3 gives bundles fields for review dates, verification and supersession. It leaves the maintenance those fields imply to the bundle owner. A scheduled, deterministic pass that does that maintenance and writes down what it did is the missing piece between a format that can say a fact is stale and a bundle that actually notices.

## The mechanism

- **One pass, pinned in time.** `anchorwatch upkeep` walks a bundle at a pinned `--as-of` instant. Freshness and verification findings come from the trust auditor, the perishables core library, through a versioned contract.
- **A queue, not edits.** Everything a human should look at becomes a queue item with a reason and its evidence. Items keep the date they were first raised, and they close only when a later pass observes the condition gone.
- **A short list of things it may write.** Apply mode writes the queue, the pass state, regenerated indexes whose link sets drifted, a restored `type` key from the migrator's manifest, and a dated entry in the bundle log. It never edits meaning, stamps a verification, invents a review date, chooses a supersession target or deletes a file.
- **Deterministic.** The same bundle at the same pinned date gives the same report byte for byte, so the pass can run from cron or CI and its output can be reviewed like any other diff.
- **Drift without credentials.** `anchorwatch drift` compares an exported definition against an exported live schema and queues each divergence. It never connects to a warehouse.

## Measured results

All runs below were captured from this repository on the pinned toolchain in `rust-toolchain.toml`.

| What was measured | Result | Captured in |
| --- | --- | --- |
| Workspace test suite | 120 tests passed, 0 failed | `cargo test --workspace --locked` |
| One dry run over the example bundle | 3 concepts, 4 queue items raised, 2 auditor findings, no files written, exit 0 | [upkeep-demo.out](../examples/upkeep-demo.out) |
| Determinism | Two dry runs at 2026-11-24 give byte identical reports | [upkeep-apply.out](../examples/upkeep-apply.out) |
| Applied pass | Writes the queue in Markdown and JSON, the pass state and one log entry | [upkeep-apply.out](../examples/upkeep-apply.out) |
| Index drift | After a fourth concept is added, the next pass raises 2 INDEX DRIFT items (expected 4 links, found 3) and regenerates both indexes. The pass after that closes both on evidence, leaving 4 open items | [upkeep-apply.out](../examples/upkeep-apply.out) |
| Definition drift | Against a live schema with one column dropped and one renamed, the check raises 2 items. Against the fixed schema it raises 0 and closes 2 | [drift-demo.out](../examples/drift-demo.out) |

## Reproduce

From a clone of this repository, run

```sh
cargo test --workspace --locked
sh examples/upkeep-demo.sh
sh examples/upkeep-apply.sh
sh examples/drift-demo.sh
```

Each script works on the committed example files or on a copy in a temporary directory. Its output should match the `.out` file committed beside it.

## Talking points

- Staleness is a queue item, not a deletion. Stale means check again, and the pass says why and with what evidence.
- The engine is deliberately narrow. It does the mechanical upkeep the format leaves to the owner and refuses every act that needs judgment.
- Byte identical reports make upkeep reviewable. A scheduled pass produces a diff a person can read.
- Drift checking works from exported files, so it needs no warehouse access and holds no vendor credential.
