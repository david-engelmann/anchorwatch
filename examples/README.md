# Examples

Run each script from the repository root. Each one works on the committed example files or on a copy in a temporary directory, and the output captured from a real run is committed beside it.

- [upkeep-demo.sh](upkeep-demo.sh) runs one dry run upkeep pass over [bundle/](bundle/) at a pinned date. Its captured output is [upkeep-demo.out](upkeep-demo.out).
- [upkeep-apply.sh](upkeep-apply.sh) shows two dry runs giving byte identical reports, then an applied pass and the files it writes. A concept is then added, the next pass regenerates the drifted indexes, and the pass after that closes those items on evidence. Its captured output is [upkeep-apply.out](upkeep-apply.out).
- [drift-demo.sh](drift-demo.sh) checks the dbt semantic manifest in [drift/](drift/) against a live schema export with one column dropped and one renamed, then against a fixed export. Its captured output is [drift-demo.out](drift-demo.out).

```sh
sh examples/upkeep-demo.sh
sh examples/upkeep-apply.sh
sh examples/drift-demo.sh
```
