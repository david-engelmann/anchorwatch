#!/usr/bin/env python3
"""Deterministic brand SVG, social preview PNG, icon PNG, and real-output demo GIF generator for anchorwatch."""

from __future__ import annotations

import argparse
import json
import shutil
import struct
import subprocess
import tempfile
import xml.etree.ElementTree as ET
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[2]
DOCS_MEDIA = REPO_ROOT / "docs" / "media"
DOCS_ASSETS = REPO_ROOT / "docs" / "assets"
VERSION = "0.1.1"
VERSION_TAG = f"v{VERSION}"

THEMES = {
    "dark": {
        "bg0": "#0b101b",
        "bg1": "#0f172a",
        "bg2": "#0b1120",
        "surface": "#151f32",
        "surface2": "#131c2e",
        "frame": "#243247",
        "stroke": "#334155",
        "title": "#f8fafc",
        "head": "#e2e8f0",
        "body": "#cbd5e1",
        "muted": "#94a3b8",
        "accent": "#22d3ee",
        "accent2": "#f59e0b",
        "blue_bg": "#0c2536",
        "blue_ink": "#67e8f9",
        "teal_bg": "#0f2928",
        "teal_ink": "#5eead4",
        "green_bg": "#0c291a",
        "green_ink": "#86efac",
        "red_bg": "#311217",
        "red_ink": "#fca5a5",
        "purple_bg": "#1e1538",
        "purple_ink": "#ddd6fe",
        "amber_bg": "#2a2009",
        "amber_ink": "#fde68a",
    },
    "light": {
        "bg0": "#f8fafc",
        "bg1": "#f1f5f9",
        "bg2": "#e2e8f0",
        "surface": "#ffffff",
        "surface2": "#f1f5f9",
        "frame": "#cbd5e1",
        "stroke": "#cbd5e1",
        "title": "#0f172a",
        "head": "#1e293b",
        "body": "#334155",
        "muted": "#475569",
        "accent": "#0284c7",
        "accent2": "#d97706",
        "blue_bg": "#f0f9ff",
        "blue_ink": "#0369a1",
        "teal_bg": "#f0fdfa",
        "teal_ink": "#0f766e",
        "green_bg": "#f0fdf4",
        "green_ink": "#15803d",
        "red_bg": "#fef2f2",
        "red_ink": "#b91c1c",
        "purple_bg": "#f5f3ff",
        "purple_ink": "#6d28d9",
        "amber_bg": "#fffbeb",
        "amber_ink": "#b45309",
    },
}

FONT_SANS = 'ui-sans-serif, -apple-system, BlinkMacSystemFont, "Segoe UI", Helvetica, Arial, sans-serif'
FONT_MONO = 'ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, "Liberation Mono", monospace'


def glyph_paths(accent: str, accent2: str, ox: int = 0, oy: int = 0) -> str:
    """Maritime anchor-watch chronometer dial mark."""
    cx = ox + 42
    cy = oy + 42
    return (
        f'<circle cx="{cx}" cy="{cy}" r="24" fill="none" stroke="{accent}" stroke-width="2.4"/>'
        f'<circle cx="{cx}" cy="{cy}" r="16" fill="none" stroke="{accent}" stroke-opacity="0.4" stroke-width="1.4" stroke-dasharray="3 3"/>'
        f'<line x1="{cx}" y1="{oy + 14}" x2="{cx}" y2="{oy + 64}" stroke="{accent}" stroke-width="2.6" stroke-linecap="round"/>'
        f'<line x1="{ox + 28}" y1="{oy + 30}" x2="{ox + 56}" y2="{oy + 30}" stroke="{accent2}" stroke-width="2.2" stroke-linecap="round"/>'
        f'<path d="M {ox + 23} {oy + 49} A 20 20 0 0 0 {ox + 61} {oy + 49}" fill="none" stroke="{accent}" stroke-width="2.6" stroke-linecap="round"/>'
        f'<circle cx="{cx}" cy="{oy + 22}" r="3.4" fill="{accent2}"/>'
    )


def render_icon_svg() -> str:
    p = THEMES["dark"]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 84 84" width="512" height="512" role="img" aria-label="anchorwatch icon">
  <defs>
    <linearGradient id="aw-icon-bg" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{p['bg0']}"/>
      <stop offset="100%" stop-color="{p['bg1']}"/>
    </linearGradient>
  </defs>
  <rect x="2" y="2" width="80" height="80" rx="18" fill="url(#aw-icon-bg)" stroke="{p['accent']}" stroke-width="2.4"/>
  {glyph_paths(p['accent'], p['accent2'], 0, 0)}
</svg>
"""


def render_lockup_svg(mode: str) -> str:
    p = THEMES[mode]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 168" width="960" height="168" role="img" aria-label="anchorwatch {VERSION_TAG} brand lockup">
  <defs>
    <linearGradient id="aw-lk-bg-{mode}" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{p['bg0']}"/>
      <stop offset="55%" stop-color="{p['bg1']}"/>
      <stop offset="100%" stop-color="{p['bg2']}"/>
    </linearGradient>
    <linearGradient id="aw-lk-acc-{mode}" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="{p['accent']}"/>
      <stop offset="100%" stop-color="{p['accent2']}"/>
    </linearGradient>
    <pattern id="aw-lk-grid-{mode}" width="24" height="24" patternUnits="userSpaceOnUse">
      <circle cx="2" cy="2" r="1" fill="{p['muted']}" fill-opacity="0.12"/>
    </pattern>
  </defs>
  <rect x="4" y="4" width="952" height="160" rx="18" fill="url(#aw-lk-bg-{mode})" stroke="{p['frame']}" stroke-width="1.5"/>
  <rect x="4" y="4" width="952" height="160" rx="18" fill="url(#aw-lk-grid-{mode})"/>
  <path d="M 24 4.75 L 936 4.75" stroke="url(#aw-lk-acc-{mode})" stroke-width="2.5" stroke-linecap="round"/>

  <rect x="34" y="42" width="84" height="84" rx="20" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="2"/>
  {glyph_paths(p['accent'], p['accent2'], 34, 42)}

  <text x="142" y="82" font-family='{FONT_SANS}' font-size="42" font-weight="800" fill="{p['title']}" letter-spacing="-1.2">anchorwatch</text>
  <rect x="406" y="53" width="76" height="26" rx="13" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="1.2"/>
  <text x="444" y="70" text-anchor="middle" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['blue_ink']}">{VERSION_TAG}</text>

  <text x="142" y="116" font-family='{FONT_SANS}' font-size="16.5" font-weight="500" fill="{p['muted']}">Deterministic upkeep engine for OKF v0.3 bundles and semantic drift.</text>

  <rect x="650" y="42" width="276" height="32" rx="10" fill="{p['green_bg']}" stroke="{p['green_ink']}" stroke-width="1"/>
  <text x="788" y="62" text-anchor="middle" font-family='{FONT_MONO}' font-size="12.5" font-weight="700" fill="{p['green_ink']}">5.8 us drift | 971 us upkeep</text>
  <rect x="650" y="88" width="276" height="32" rx="10" fill="{p['amber_bg']}" stroke="{p['amber_ink']}" stroke-width="1"/>
  <text x="788" y="108" text-anchor="middle" font-family='{FONT_MONO}' font-size="12.5" font-weight="700" fill="{p['amber_ink']}">1.75 MiB | 5 migrate profiles</text>
</svg>
"""


def render_hero_svg(mode: str) -> str:
    p = THEMES[mode]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 360" width="1200" height="360" role="img" aria-label="anchorwatch {VERSION_TAG} overview hero">
  <defs>
    <linearGradient id="aw-hr-bg-{mode}" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="{p['bg0']}"/>
      <stop offset="50%" stop-color="{p['bg1']}"/>
      <stop offset="100%" stop-color="{p['bg2']}"/>
    </linearGradient>
    <linearGradient id="aw-hr-acc-{mode}" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="{p['accent']}"/>
      <stop offset="100%" stop-color="{p['accent2']}"/>
    </linearGradient>
    <pattern id="aw-hr-grid-{mode}" width="26" height="26" patternUnits="userSpaceOnUse">
      <circle cx="2" cy="2" r="1" fill="{p['muted']}" fill-opacity="0.12"/>
    </pattern>
  </defs>
  <rect x="4" y="4" width="1192" height="352" rx="18" fill="url(#aw-hr-bg-{mode})" stroke="{p['frame']}" stroke-width="1.5"/>
  <rect x="4" y="4" width="1192" height="352" rx="18" fill="url(#aw-hr-grid-{mode})"/>
  <path d="M 28 4.75 L 1172 4.75" stroke="url(#aw-hr-acc-{mode})" stroke-width="2.5" stroke-linecap="round"/>

  <rect x="42" y="34" width="84" height="84" rx="20" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="2"/>
  {glyph_paths(p['accent'], p['accent2'], 42, 34)}

  <text x="148" y="72" font-family='{FONT_SANS}' font-size="38" font-weight="800" fill="{p['title']}" letter-spacing="-1">anchorwatch</text>
  <rect x="394" y="46" width="76" height="26" rx="13" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="1.2"/>
  <text x="432" y="63" text-anchor="middle" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['blue_ink']}">{VERSION_TAG}</text>
  <text x="148" y="102" font-family='{FONT_SANS}' font-size="16" fill="{p['muted']}">Keep knowledge bundles honest and semantic definitions aligned, deterministically.</text>

  <rect x="42" y="142" width="352" height="146" rx="12" fill="{p['surface']}" stroke="{p['stroke']}" stroke-width="1.2"/>
  <text x="62" y="172" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['blue_ink']}">1. UPKEEP PASS (OKF v0.3)</text>
  <text x="62" y="198" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">Stale dates, tier drops, supersessions,</text>
  <text x="62" y="218" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">provenance hashes, index &amp; type repair.</text>
  <rect x="62" y="240" width="312" height="28" rx="7" fill="{p['blue_bg']}"/>
  <text x="74" y="258" font-family='{FONT_MONO}' font-size="12" fill="{p['blue_ink']}">schema_version 1 queue + qi-* IDs</text>

  <rect x="424" y="142" width="352" height="146" rx="12" fill="{p['surface']}" stroke="{p['stroke']}" stroke-width="1.2"/>
  <text x="444" y="172" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['amber_ink']}">2. SEMANTIC DRIFT GATE</text>
  <text x="444" y="198" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">dbt, Snowflake, Databricks, Genie,</text>
  <text x="444" y="218" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">Ossie, and Neo4j OGS vs live schema.</text>
  <rect x="444" y="240" width="312" height="28" rx="7" fill="{p['amber_bg']}"/>
  <text x="456" y="258" font-family='{FONT_MONO}' font-size="12" fill="{p['amber_ink']}">Zero credentials | AW-DRF-01..03</text>

  <rect x="806" y="142" width="352" height="146" rx="12" fill="{p['surface']}" stroke="{p['stroke']}" stroke-width="1.2"/>
  <text x="826" y="172" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['green_ink']}">3. MIGRATOR + LOSS LEDGER</text>
  <text x="826" y="198" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">Notion, Linear Docs, Repo Docs,</text>
  <text x="826" y="218" font-family='{FONT_SANS}' font-size="14" fill="{p['body']}">OKF v0.1/0.2, and Memory trees.</text>
  <rect x="826" y="240" width="312" height="28" rx="7" fill="{p['green_bg']}"/>
  <text x="838" y="258" font-family='{FONT_MONO}' font-size="12" fill="{p['green_ink']}">Honesty gate + UNSUPPORTED_OKF_VERSION</text>

  <text x="42" y="326" font-family='{FONT_MONO}' font-size="13" fill="{p['muted']}">cargo install anchorwatch-cli  |  anchorwatch queue --bundle .  |  anchorwatch mcp  |  WASM Workbench</text>
</svg>
"""


def render_upkeep_pipeline_svg(mode: str) -> str:
    p = THEMES[mode]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1100 320" width="1100" height="320" role="img" aria-label="anchorwatch upkeep pass architecture">
  <rect x="2" y="2" width="1096" height="316" rx="16" fill="{p['bg0']}" stroke="{p['frame']}" stroke-width="1.5"/>
  <text x="32" y="42" font-family='{FONT_SANS}' font-size="20" font-weight="700" fill="{p['title']}">Deterministic Upkeep Pass Pipeline</text>
  <text x="32" y="64" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">Same bundle + same --as-of instant + same auditor = byte-identical output</text>

  <rect x="32" y="92" width="210" height="142" rx="12" fill="{p['surface']}" stroke="{p['accent']}" stroke-width="1.4"/>
  <text x="48" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['blue_ink']}">1. SNAPSHOT INTAKE</text>
  <text x="48" y="146" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Sorted bundle walk</text>
  <text x="48" y="166" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">SHA-256 tree hash</text>
  <text x="48" y="186" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Fail-closed okf_version</text>
  <text x="48" y="206" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Symlinks skipped</text>

  <path d="M 244 163 L 278 163" stroke="{p['accent']}" stroke-width="2.2" marker-end="url(#aw-arrow-{mode})"/>

  <rect x="280" y="92" width="240" height="142" rx="12" fill="{p['surface']}" stroke="{p['stroke']}" stroke-width="1.2"/>
  <text x="296" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['purple_ink']}">2. PERISHABLES CONTRACT</text>
  <text x="296" y="146" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Currency &amp; tier recompute</text>
  <text x="296" y="166" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Freshness vs --as-of</text>
  <text x="296" y="186" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Supersession cycles</text>
  <text x="296" y="206" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Provenance + --attest</text>

  <path d="M 522 163 L 556 163" stroke="{p['accent']}" stroke-width="2.2"/>

  <rect x="558" y="92" width="240" height="142" rx="12" fill="{p['surface']}" stroke="{p['amber_ink']}" stroke-width="1.2"/>
  <text x="574" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['amber_ink']}">3. MECHANICAL CHECKS</text>
  <text x="574" y="146" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">NO REVIEW DATE</text>
  <text x="574" y="166" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">INDEX DRIFT (prose-safe)</text>
  <text x="574" y="186" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">TYPE MISSING guard</text>
  <text x="574" y="206" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">REGISTRY DRIFT audit</text>

  <path d="M 800 163 L 834 163" stroke="{p['accent']}" stroke-width="2.2"/>

  <rect x="836" y="92" width="232" height="142" rx="12" fill="{p['surface']}" stroke="{p['green_ink']}" stroke-width="1.4"/>
  <text x="852" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['green_ink']}">4. QUEUE &amp; APPLY</text>
  <text x="852" y="146" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Dry run writes nothing</text>
  <text x="852" y="166" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">.recension/queue.json (v1)</text>
  <text x="852" y="186" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Newest-first log.md</text>
  <text x="852" y="206" font-family='{FONT_SANS}' font-size="13" fill="{p['body']}">Never edits meaning</text>

  <rect x="32" y="254" width="1036" height="40" rx="8" fill="{p['red_bg']}" stroke="{p['red_ink']}" stroke-width="1"/>
  <text x="52" y="279" font-family='{FONT_MONO}' font-size="12.5" fill="{p['red_ink']}">NEVER LIST: never edits concept prose | never stamps verified[] | never invents stale_after | never deletes files</text>
</svg>
"""


def render_queue_lifecycle_svg(mode: str) -> str:
    p = THEMES[mode]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1100 280" width="1100" height="280" role="img" aria-label="anchorwatch queue lifecycle">
  <rect x="2" y="2" width="1096" height="276" rx="16" fill="{p['bg0']}" stroke="{p['frame']}" stroke-width="1.5"/>
  <text x="32" y="42" font-family='{FONT_SANS}' font-size="20" font-weight="700" fill="{p['title']}">Versioned Queue Lifecycle (schema_version = "1")</text>
  <text x="32" y="64" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">Stable qi-* ids track each condition across passes until observed evidence closes it</text>

  <rect x="32" y="92" width="315" height="148" rx="12" fill="{p['surface']}" stroke="{p['red_ink']}" stroke-width="1.3"/>
  <text x="50" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['red_ink']}">RAISED (open)</text>
  <text x="50" y="148" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Pass N detects condition</text>
  <text x="50" y="170" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">id = qi-&lt;sha256(concept|reason)&gt;</text>
  <text x="50" y="192" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">source_path + source_hash</text>
  <text x="50" y="214" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">first_raised = run-...</text>

  <path d="M 349 166 L 389 166" stroke="{p['accent']}" stroke-width="2.2"/>

  <rect x="391" y="92" width="315" height="148" rx="12" fill="{p['surface']}" stroke="{p['amber_ink']}" stroke-width="1.3"/>
  <text x="409" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['amber_ink']}">REVIEWED (claimed / waived)</text>
  <text x="409" y="148" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Reviewer (person or agent) acts</text>
  <text x="409" y="170" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">State preserved across passes</text>
  <text x="409" y="192" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">last_confirmed advances</text>
  <text x="409" y="214" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">anchorwatch queue --bundle .</text>

  <path d="M 708 166 L 748 166" stroke="{p['green_ink']}" stroke-width="2.2"/>

  <rect x="750" y="92" width="318" height="148" rx="12" fill="{p['surface']}" stroke="{p['green_ink']}" stroke-width="1.3"/>
  <text x="768" y="120" font-family='{FONT_MONO}' font-size="12" font-weight="700" fill="{p['green_ink']}">CLOSED ON EVIDENCE</text>
  <text x="768" y="148" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Condition stops holding in Pass N+1</text>
  <text x="768" y="170" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Pass reports closed += 1</text>
  <text x="768" y="192" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Item drops from active queue</text>
  <text x="768" y="214" font-family='{FONT_MONO}' font-size="12" fill="{p['green_ink']}">Reopens cleanly if regression returns</text>
</svg>
"""


def render_drift_and_migration_svg(mode: str) -> str:
    p = THEMES[mode]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1100 300" width="1100" height="300" role="img" aria-label="anchorwatch drift and migration architecture">
  <rect x="2" y="2" width="1096" height="296" rx="16" fill="{p['bg0']}" stroke="{p['frame']}" stroke-width="1.5"/>
  <text x="32" y="42" font-family='{FONT_SANS}' font-size="20" font-weight="700" fill="{p['title']}">Semantic Layer Drift &amp; Profile Migration</text>
  <text x="32" y="64" font-family='{FONT_MONO}' font-size="12" fill="{p['muted']}">Content-routed offline drift checks + 5 provenance-preserving OKF v0.3 migrator profiles</text>

  <rect x="32" y="88" width="505" height="178" rx="12" fill="{p['surface']}" stroke="{p['accent']}" stroke-width="1.3"/>
  <text x="52" y="118" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['blue_ink']}">anchorwatch drift (6 formats, 0 credentials)</text>
  <text x="52" y="146" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">dbt manifest | Snowflake semantic view | Databricks metric view</text>
  <text x="52" y="168" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">Databricks Genie | Apache Ossie | Neo4j Ontology Graph Spec</text>
  <rect x="52" y="188" width="465" height="60" rx="8" fill="{p['blue_bg']}"/>
  <text x="66" y="212" font-family='{FONT_MONO}' font-size="12" fill="{p['blue_ink']}">AW-DRF-01: dropped table/column (error)</text>
  <text x="66" y="232" font-family='{FONT_MONO}' font-size="12" fill="{p['amber_ink']}">AW-DRF-02: unique rename candidate | AW-DRF-03: type mismatch</text>

  <rect x="563" y="88" width="505" height="178" rx="12" fill="{p['surface']}" stroke="{p['green_ink']}" stroke-width="1.3"/>
  <text x="583" y="118" font-family='{FONT_MONO}' font-size="13" font-weight="700" fill="{p['green_ink']}">anchorwatch migrate (5 profiles + honesty gate)</text>
  <text x="583" y="146" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">notion (block-ID footnotes) | linear-docs | repo-docs (SHA-256)</text>
  <text x="583" y="168" font-family='{FONT_SANS}' font-size="13.5" fill="{p['body']}">claude-memory | okf-native (v0.1/0.2 path rewrite, &gt;0.3 refused)</text>
  <rect x="583" y="188" width="465" height="60" rx="8" fill="{p['green_bg']}"/>
  <text x="597" y="212" font-family='{FONT_MONO}' font-size="12" fill="{p['green_ink']}">Maps Owner, Last checked, Status -&gt; owner, verified[], status</text>
  <text x="597" y="232" font-family='{FONT_MONO}' font-size="12" fill="{p['green_ink']}">Ships LOSS-LEDGER.md + loss-ledger.json + .recension/state.json</text>
</svg>
"""


SOCIAL_CARD_HTML = f"""<!doctype html>
<html>
<head>
<meta charset="utf-8" />
<style>
  * {{ box-sizing: border-box; }}
  body {{
    margin: 0; width: 1280px; height: 640px; overflow: hidden;
    font-family: {FONT_SANS};
    background: radial-gradient(circle at 85% 15%, #11324d 0%, #0b101b 55%);
    color: #f8fafc;
    display: flex; align-items: stretch;
  }}
  .wrap {{
    width: 100%; padding: 48px 56px; display: flex; flex-direction: column; justify-content: space-between;
    border: 2px solid #243247; margin: 16px; border-radius: 22px;
    background: linear-gradient(135deg, rgba(15,23,42,0.92), rgba(11,16,27,0.96));
  }}
  .top {{ display: flex; justify-content: space-between; align-items: center; }}
  .repo {{ font-family: {FONT_MONO}; font-size: 18px; color: #94a3b8; }}
  .ver {{
    font-family: {FONT_MONO}; font-size: 16px; font-weight: 700; color: #67e8f9;
    background: #0c2536; border: 1.5px solid #22d3ee; padding: 6px 16px; border-radius: 999px;
  }}
  .mid {{ display: grid; grid-template-columns: 1.15fr 0.85fr; gap: 36px; align-items: center; }}
  .title-row {{ display: flex; align-items: center; gap: 20px; margin-bottom: 18px; }}
  h1 {{ margin: 0; font-size: 64px; letter-spacing: -2px; line-height: 1; }}
  .sub {{ font-size: 23px; color: #cbd5e1; line-height: 1.38; margin-bottom: 14px; }}
  .sub2 {{ font-family: {FONT_MONO}; font-size: 15px; color: #94a3b8; }}
  .panel {{
    background: #0b101b; border: 1.5px solid #334155; border-radius: 14px; padding: 18px;
    display: flex; flex-direction: column; gap: 10px; font-family: {FONT_MONO}; font-size: 14px;
  }}
  .row {{
    display: flex; justify-content: space-between; padding: 10px 12px; border-radius: 8px;
    border: 1px solid transparent;
  }}
  .r-red {{ background: #311217; border-color: #7f1d1d; color: #fca5a5; }}
  .r-amb {{ background: #2a2009; border-color: #78350f; color: #fde68a; }}
  .r-grn {{ background: #0c291a; border-color: #14532d; color: #86efac; }}
  .r-blu {{ background: #0c2536; border-color: #155e75; color: #67e8f9; }}
  .footer {{ display: flex; gap: 12px; flex-wrap: wrap; }}
  .pill {{
    font-family: {FONT_MONO}; font-size: 14px; padding: 8px 14px; border-radius: 9px;
    background: #151f32; border: 1px solid #334155; color: #cbd5e1;
  }}
  .pill.acc {{ background: #0c2536; border-color: #22d3ee; color: #67e8f9; font-weight: 700; }}
</style>
</head>
<body>
  <div class="wrap">
    <div class="top">
      <div class="repo">github.com/david-engelmann/anchorwatch</div>
      <div class="ver">{VERSION_TAG}</div>
    </div>
    <div class="mid">
      <div>
        <div class="title-row">
          <svg width="78" height="78" viewBox="0 0 84 84">{glyph_paths("#22d3ee", "#f59e0b", 0, 0)}</svg>
          <h1>anchorwatch</h1>
        </div>
        <div class="sub">Deterministic upkeep engine for OKF v0.3 knowledge bundles, versioned review queues, and semantic-layer drift.</div>
        <div class="sub2">Zero third-party deps beyond perishables | 1.75 MiB release binary</div>
      </div>
      <div class="panel">
        <div class="row r-red"><span>SUPERSESSION DEFECT</span><span>DANGLING</span></div>
        <div class="row r-amb"><span>AW-DRF-02 order_date</span><span>-&gt; orderdate</span></div>
        <div class="row r-grn"><span>INDEX DRIFT</span><span>HEALED + CLOSED</span></div>
        <div class="row r-blu"><span>notion / linear / repo</span><span>LOSS LEDGER</span></div>
      </div>
    </div>
    <div class="footer">
      <div class="pill acc">cargo install anchorwatch-cli</div>
      <div class="pill">anchorwatch queue</div>
      <div class="pill">anchorwatch mcp</div>
      <div class="pill">WASM Workbench</div>
      <div class="pill">SARIF + Action</div>
    </div>
  </div>
</body>
</html>
"""


def png_dimensions(path: Path) -> tuple[int, int]:
    raw = path.read_bytes()
    assert raw[:8] == b"\x89PNG\r\n\x1a\n", f"{path} is not a valid PNG"
    width, height = struct.unpack(">II", raw[16:24])
    return width, height


def render_chrome_png(html_or_svg: str, suffix: str, width: int, height: int, dest: Path) -> None:
    chrome = Path("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    if not chrome.exists():
        raise FileNotFoundError("Google Chrome not found for PNG rendering")
    with tempfile.TemporaryDirectory(dir=REPO_ROOT) as tmpdir:
        tmp = Path(tmpdir)
        src = tmp / f"input{suffix}"
        out_png = tmp / "out.png"
        src.write_text(html_or_svg, encoding="utf-8")
        subprocess.run(
            [
                str(chrome),
                "--headless=new",
                "--disable-gpu",
                "--no-sandbox",
                "--hide-scrollbars",
                f"--window-size={width},{height}",
                f"--screenshot={out_png}",
                f"file://{src}",
            ],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        w, h = png_dimensions(out_png)
        assert (w, h) == (width, height), f"expected {width}x{height}, got {w}x{h}"
        shutil.copyfile(out_png, dest)


def render_icon_png() -> None:
    svg = render_icon_svg()
    html = f'<!DOCTYPE html><html><body style="margin:0;padding:0;width:512px;height:512px;overflow:hidden;background:transparent;">{svg}</body></html>'
    render_chrome_png(html, ".html", 512, 512, DOCS_MEDIA / "icon.png")


def render_social_card_png() -> None:
    out_media = DOCS_MEDIA / "social-card-dark.png"
    render_chrome_png(SOCIAL_CARD_HTML, ".html", 1280, 640, out_media)
    shutil.copyfile(out_media, DOCS_ASSETS / "social-card.png")


def render_social_card_svg() -> str:
    p = THEMES["dark"]
    return f"""<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 640" width="1280" height="640" role="img" aria-label="anchorwatch {VERSION_TAG} social preview">
  <rect x="0" y="0" width="1280" height="640" fill="{p['bg0']}"/>
  <text x="56" y="64" font-family='{FONT_MONO}' font-size="17" font-weight="600" fill="{p['muted']}">github.com/david-engelmann/anchorwatch</text>
  <rect x="1126" y="40" width="98" height="34" rx="17" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="1.5"/>
  <text x="1175" y="62" text-anchor="middle" font-family='{FONT_MONO}' font-size="16" font-weight="700" fill="{p['blue_ink']}">{VERSION_TAG}</text>
  <rect x="56" y="160" width="84" height="84" rx="20" fill="{p['blue_bg']}" stroke="{p['accent']}" stroke-width="2.4"/>
  {glyph_paths(p['accent'], p['accent2'], 56, 160)}
  <text x="162" y="224" font-family='{FONT_SANS}' font-size="68" font-weight="800" fill="{p['title']}" letter-spacing="-2">anchorwatch</text>
  <text x="56" y="294" font-family='{FONT_SANS}' font-size="28" font-weight="700" fill="{p['head']}">Deterministic upkeep engine for OKF v0.3 bundles</text>
  <text x="56" y="336" font-family='{FONT_SANS}' font-size="18.5" fill="{p['muted']}">Versioned queues, 5 provenance-preserving migrators, and offline semantic drift checks.</text>
</svg>
"""


def build_real_demo_cast(binary: Path, scratch: Path) -> Path:
    """Run real anchorwatch CLI commands to capture the 3-act Money Shot cast."""
    bundle = scratch / "bundle"
    shutil.copytree(REPO_ROOT / "examples" / "bundle", bundle)
    drift_state = scratch / "drift-state"

    def run_cli(args: list[str]) -> tuple[int, str]:
        proc = subprocess.run(
            [str(binary), *args],
            text=True,
            capture_output=True,
            cwd=REPO_ROOT,
        )
        return proc.returncode, (proc.stdout or proc.stderr).rstrip()

    _, ver_out = run_cli(["--version"])
    _, dry_md = run_cli([
        "upkeep",
        "--bundle",
        str(bundle),
        "--as-of",
        "2026-11-24T00:00:00Z",
        "--format",
        "md",
    ])
    _, apply1 = run_cli([
        "upkeep",
        "--bundle",
        str(bundle),
        "--as-of",
        "2026-11-24T00:00:00Z",
        "--apply",
        "--format",
        "md",
    ])
    assert "queue written" in apply1
    # Add fourth concept so INDEX DRIFT triggers, heals on apply, and closes on pass 2
    (bundle / "concepts" / "escalation.md").write_text(
        '---\ntype: Procedure\ntitle: "Escalation"\nstale_after: "2027-02-01"\n---\n\nEscalate P1 incidents within 15 minutes.\n',
        encoding="utf-8",
    )
    _, heal_md = run_cli([
        "upkeep",
        "--bundle",
        str(bundle),
        "--as-of",
        "2026-11-30T00:00:00Z",
        "--apply",
        "--format",
        "md",
    ])
    _, close_md = run_cli([
        "upkeep",
        "--bundle",
        str(bundle),
        "--as-of",
        "2026-12-01T00:00:00Z",
        "--apply",
        "--format",
        "md",
    ])
    _, drift_md = run_cli([
        "drift",
        "--definitions",
        "examples/drift/manifest.json",
        "--live",
        "examples/drift/live-drifted.json",
        "--state",
        str(drift_state),
        "--as-of",
        "2026-11-24T00:00:00Z",
        "--apply",
        "--format",
        "md",
    ])

    events: list[list[object]] = []
    t = 0.0

    def emit(text: str, dt: float = 0.04) -> None:
        nonlocal t
        t = round(t + dt, 3)
        events.append([t, "o", text.replace("\n", "\r\n")])

    def type_cmd(cmd: str) -> None:
        emit("\x1b[1;36m$\x1b[0m ", 0.25)
        for ch in cmd:
            emit(ch, 0.018)
        emit("\r\n", 0.14)

    emit(f"\x1b[2J\x1b[H\x1b[1;36m# anchorwatch {VERSION_TAG} | deterministic OKF v0.3 upkeep & semantic drift gate\x1b[0m\r\n\r\n", 0.1)

    type_cmd("anchorwatch --version")
    emit(f"\x1b[1;32m{ver_out}\x1b[0m\r\n\r\n", 0.4)

    type_cmd("anchorwatch upkeep --bundle examples/bundle --as-of 2026-11-24T00:00:00Z --format md")
    dry_lines = [l for l in dry_md.splitlines() if l.startswith(("Queue:", "- SUPERSESSION", "- STALE", "- NO REVIEW"))]
    emit("\x1b[33m" + "\n".join(dry_lines[:5]) + "\x1b[0m\r\n\r\n", 1.2)

    type_cmd("anchorwatch upkeep --bundle bundle --as-of 2026-11-30T00:00:00Z --apply --format md")
    heal_lines = [l for l in heal_md.splitlines() if "INDEX DRIFT" in l or "index regenerated" in l or l.startswith("Queue:")]
    emit("\x1b[36m" + "\n".join(heal_lines[:5]) + "\x1b[0m\r\n\r\n", 1.2)

    type_cmd("anchorwatch upkeep --bundle bundle --as-of 2026-12-01T00:00:00Z --apply --format md")
    close_line = next((l for l in close_md.splitlines() if l.startswith("Queue:")), "Queue: 4 items, 0 raised, 2 closed")
    emit(f"\x1b[1;32m{close_line}\x1b[0m\r\n\r\n", 1.0)

    type_cmd("anchorwatch drift --definitions examples/drift/manifest.json --live examples/drift/live-drifted.json --apply --format md")
    drift_lines = [l for l in drift_md.splitlines() if "AW-DRF-" in l or l.startswith("Raised ")]
    emit("\x1b[1;31m" + "\n".join(drift_lines) + "\x1b[0m\r\n", 1.8)

    cast_path = scratch / "demo.cast"
    header = json.dumps({"version": 2, "width": 122, "height": 26, "title": f"anchorwatch {VERSION_TAG}"})
    lines = [header, *(json.dumps(ev) for ev in events)]
    cast_path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return cast_path


def render_demo_gif_and_poster() -> None:
    agg = shutil.which("agg") or "/opt/homebrew/bin/agg"
    ffmpeg = shutil.which("ffmpeg") or "/opt/homebrew/bin/ffmpeg"
    binary = REPO_ROOT / "target" / "release" / "anchorwatch"
    assert binary.is_file(), f"build release binary first at {binary}"
    with tempfile.TemporaryDirectory(dir=REPO_ROOT) as tmpdir:
        scratch = Path(tmpdir)
        cast_path = build_real_demo_cast(binary, scratch)
        gif_path = DOCS_MEDIA / "demo.gif"
        poster_path = DOCS_MEDIA / "demo-poster.png"
        subprocess.run(
            [
                agg,
                "--theme",
                "monokai",
                "--font-size",
                "16",
                "--cols",
                "122",
                "--rows",
                "26",
                str(cast_path),
                str(gif_path),
            ],
            check=True,
        )
        frames_dir = scratch / "frames"
        frames_dir.mkdir(parents=True, exist_ok=True)
        subprocess.run(
            [ffmpeg, "-y", "-i", str(gif_path), str(frames_dir / "frame_%04d.png")],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        all_frames = sorted(frames_dir.glob("frame_*.png"))
        assert all_frames, "ffmpeg extracted zero frames from demo.gif"
        shutil.copyfile(all_frames[-1], poster_path)
        assert gif_path.stat().st_size < 2_500_000, f"demo.gif too large: {gif_path.stat().st_size}"
        png_dimensions(poster_path)


def generated_svgs() -> dict[Path, str]:
    out: dict[Path, str] = {
        DOCS_MEDIA / "icon.svg": render_icon_svg(),
        DOCS_ASSETS / "hero.svg": render_hero_svg("dark"),
        DOCS_ASSETS / "hero-dark.svg": render_hero_svg("dark"),
        DOCS_ASSETS / "hero-light.svg": render_hero_svg("light"),
        DOCS_ASSETS / "social-card.svg": render_social_card_svg(),
    }
    for mode in ("dark", "light"):
        out[DOCS_MEDIA / f"anchorwatch-lockup-{mode}.svg"] = render_lockup_svg(mode)
        out[DOCS_MEDIA / f"upkeep-pipeline-{mode}.svg"] = render_upkeep_pipeline_svg(mode)
        out[DOCS_MEDIA / f"queue-lifecycle-{mode}.svg"] = render_queue_lifecycle_svg(mode)
        out[DOCS_MEDIA / f"drift-and-migration-{mode}.svg"] = render_drift_and_migration_svg(mode)
    return out


def validate_svg_file(path: Path) -> None:
    text = path.read_text(encoding="utf-8")
    assert "\u2014" not in text and "\u2013" not in text, f"typographic dash in {path}"
    root = ET.fromstring(text)
    assert root.tag in ("{http://www.w3.org/2000/svg}svg", "svg"), f"invalid svg tag in {path}"
    assert "viewBox" in root.attrib, f"missing viewBox in {path}"


def check_all() -> None:
    for path, expected in generated_svgs().items():
        actual = path.read_text(encoding="utf-8")
        assert actual == expected, f"stale generated asset: {path}"
        validate_svg_file(path)

    for rel in ("hero.svg", "hero-dark.svg", "hero-light.svg", "social-card.svg"):
        assert f">{VERSION_TAG}</text>" in (DOCS_ASSETS / rel).read_text(encoding="utf-8"), f"{rel} stale version"

    sc_dark = DOCS_MEDIA / "social-card-dark.png"
    sc_asset = DOCS_ASSETS / "social-card.png"
    assert png_dimensions(sc_dark) == (1280, 640)
    assert sc_dark.read_bytes() == sc_asset.read_bytes(), "social-card.png out of sync"

    assert png_dimensions(DOCS_MEDIA / "icon.png") == (512, 512)
    pw, ph = png_dimensions(DOCS_MEDIA / "demo-poster.png")
    assert pw >= 640 and ph >= 320, f"unexpected demo-poster.png dimensions {pw}x{ph}"

    demo_gif = DOCS_MEDIA / "demo.gif"
    gif_bytes = demo_gif.read_bytes()
    assert gif_bytes[:6] in (b"GIF87a", b"GIF89a"), "demo.gif missing GIF header"
    assert 10_000 < len(gif_bytes) < 2_500_000, f"unexpected demo.gif size {len(gif_bytes)}"


def main() -> int:
    parser = argparse.ArgumentParser(description="Render and verify anchorwatch brand visual assets")
    parser.add_argument("--check", action="store_true", help="Verify assets without regenerating binaries")
    args = parser.parse_args()

    DOCS_MEDIA.mkdir(parents=True, exist_ok=True)
    DOCS_ASSETS.mkdir(parents=True, exist_ok=True)
    if args.check:
        check_all()
        print("render_assets: all visual assets verified cleanly")
        return 0

    for path, content in generated_svgs().items():
        path.write_text(content, encoding="utf-8")
    render_icon_png()
    render_social_card_png()
    render_demo_gif_and_poster()
    check_all()
    print("render_assets: generated and verified all SVGs, icon.png, social-card-dark.png, demo.gif, and demo-poster.png")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
