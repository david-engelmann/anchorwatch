# 60-Second Quickstart

## 1. Dry-run upkeep over the example bundle

```sh
anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md
```

Dry-run mode evaluates everything and writes nothing. It detects:
- `SUPERSESSION DEFECT` on `concepts/old-pricing.md` (`DANGLING_SUPERSEDED_BY`)
- `STALE` on `concepts/refund-window.md` (`STALE_BUT_STABLE`)
- `NO REVIEW DATE` on `concepts/old-pricing.md` and `concepts/support-hours.md`

## 2. Apply safe upkeep writes and inspect the versioned queue

```sh
anchorwatch upkeep --bundle ./my-bundle --as-of 2026-11-24T00:00:00Z --apply --format json
anchorwatch queue --bundle ./my-bundle --format json
```

Apply mode writes:
- `.recension/queue.json` (`schema_version = "1"`) and `.recension/queue.md`
- `.recension/pass-state.json`
- Regenerated prose-free `index.md` files that drifted
- Restored `type` keys when `.recension/state.json` tracks a stripped concept
- A newest-first dated entry in `log.md`

## 3. Check semantic-layer drift without credentials

```sh
anchorwatch drift \
  --definitions examples/drift/manifest.json \
  --live examples/drift/live-drifted.json \
  --state /tmp/drift-state \
  --as-of 2026-11-24T00:00:00Z \
  --apply \
  --format md
```

Run `sh examples/upkeep-demo.sh`, `sh examples/upkeep-apply.sh`, and `sh examples/drift-demo.sh` from a clone to reproduce every recorded transcript.
