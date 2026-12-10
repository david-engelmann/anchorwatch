# Security Policy

## Supported Versions

Security fixes land on the `0.1.x` release line.

## Security Model

- `anchorwatch-core` performs zero network I/O and refuses symlinks escaping or redirecting bundle roots.
- `anchorwatch upkeep` is a dry run by default and never executes `Attested Computation` code unless `--attest` is explicitly passed.
- `anchorwatch drift` operates strictly on exported definition and live schema files; it never connects to a warehouse or holds vendor credentials.
- `anchorwatch mcp` exposes strictly read-only tools (`readOnlyHint: true`, `openWorldHint: false`) and never mutates bundles or spawns interpreters.

## Reporting a Vulnerability

Do not open a public issue for a suspected security vulnerability. Report vulnerabilities privately through [GitHub Security Advisories](https://github.com/david-engelmann/anchorwatch/security/advisories/new) with a minimal synthetic bundle or fixture, the affected version, and reproduction steps.
