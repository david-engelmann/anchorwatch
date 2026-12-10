#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use anchorwatch_core::drift::{StubDriftAuditor, run_drift_check_in_memory};
use anchorwatch_core::json::{Json, Parsed, parse};
use anchorwatch_core::perishables::PerishablesAuditor;
use anchorwatch_core::upkeep::{Mode, run_pass_in_memory};
use wasm_bindgen::prelude::*;

fn preset_json(
    id: &str,
    label: &str,
    mode: &str,
    summary: &str,
    as_of: &str,
    files: &[(&str, &str)],
    def_name: &str,
) -> Json {
    let file_objs: Vec<Json> = files
        .iter()
        .map(|(path, content)| {
            Json::obj(vec![
                ("content", Json::Str((*content).to_string())),
                ("path", Json::Str((*path).to_string())),
            ])
        })
        .collect();
    Json::obj(vec![
        ("as_of", Json::Str(as_of.to_string())),
        ("definitions_name", Json::Str(def_name.to_string())),
        ("files", Json::Arr(file_objs)),
        ("id", Json::Str(id.to_string())),
        ("label", Json::Str(label.to_string())),
        ("mode", Json::Str(mode.to_string())),
        ("summary", Json::Str(summary.to_string())),
    ])
}

/// Returns the 6 built-in interactive presets as JSON.
#[wasm_bindgen]
pub fn presets_json() -> String {
    let p1_files = [
        (
            "index.md",
            "---\nokf_version: \"0.3\"\ntitle: \"Support Handbook\"\n---\n\n# Support Handbook\n\n# concepts\n\n* [Old Pricing](concepts/old-pricing.md)\n* [Refund Window](concepts/refund-window.md)\n* [Support Hours](concepts/support-hours.md)\n",
        ),
        (
            "concepts/index.md",
            "# concepts\n\n* [Old Pricing](old-pricing.md)\n* [Refund Window](refund-window.md)\n* [Support Hours](support-hours.md)\n",
        ),
        (
            "concepts/old-pricing.md",
            "---\ntype: Policy\ntitle: \"Old Pricing\"\nstatus: deprecated\nsuperseded_by: concepts/pricing.md\n---\n\nLegacy pricing schedule retired in Q3.\n",
        ),
        (
            "concepts/refund-window.md",
            "---\ntype: Policy\ntitle: \"Refund Window\"\nstatus: stable\nstale_after: \"2026-11-01\"\nverified:\n  - by: \"human:finance-lead\"\n    at: \"2026-10-01T00:00:00Z\"\n---\n\nRefunds are accepted within 30 calendar days.\n",
        ),
        (
            "concepts/support-hours.md",
            "---\ntype: Runbook\ntitle: \"Support Hours\"\nstatus: stable\n---\n\nLive support is staffed 09:00-17:00 UTC Monday through Friday.\n",
        ),
        ("log.md", "# Bundle Update Log\n"),
    ];

    let p2_files = [
        (
            "index.md",
            "---\nokf_version: \"0.3\"\ntitle: \"Revenue Metrics\"\n---\n\n# Revenue Metrics\n\n# metrics\n\n* [Net Revenue](metrics/net-revenue.md)\n",
        ),
        (
            "metrics/index.md",
            "# metrics\n\n* [Net Revenue](net-revenue.md)\n",
        ),
        (
            "metrics/net-revenue.md",
            "---\ntype: Metric\ntitle: \"Net Revenue\"\nstatus: stable\ngenerated:\n  at: \"2026-06-01T00:00:00Z\"\nstale_after: \"2026-09-01\"\nverified:\n  - by: \"human:cfo\"\n    at: \"2026-06-05T00:00:00Z\"\n---\n\nNet settled revenue after refunds and chargebacks.\n",
        ),
        ("log.md", "# Bundle Update Log\n"),
    ];

    let p3_files = [
        (
            "index.md",
            "---\nokf_version: \"0.3\"\ntitle: \"Ops Bundle\"\n---\n\n# Ops Bundle\n\n# concepts\n\n* [Deploy](concepts/deploy.md)\n",
        ),
        (
            "concepts/index.md",
            "# concepts\n\n* [Deploy](deploy.md)\n",
        ),
        (
            "concepts/deploy.md",
            "---\ntype: Runbook\ntitle: \"Deploy\"\nstale_after: \"2027-03-01\"\n---\n\nZero-downtime deploy checklist.\n",
        ),
        (
            "concepts/rollback.md",
            "---\ntype: Runbook\ntitle: \"Rollback\"\nstale_after: \"2027-03-01\"\n---\n\nNewly added concept not yet listed in index.md or concepts/index.md.\n",
        ),
        ("log.md", "# Bundle Update Log\n"),
    ];

    let p4_files = [
        (
            "index.md",
            "---\nokf_version: \"0.3\"\ntitle: \"Migrated Knowledge\"\n---\n\n# Migrated Knowledge\n\n# concepts\n\n* [Escalation](concepts/escalation.md)\n",
        ),
        (
            "concepts/index.md",
            "# concepts\n\n* [Escalation](escalation.md)\n",
        ),
        (
            "concepts/escalation.md",
            "---\ntitle: \"Escalation\"\nstale_after: \"2027-03-01\"\n---\n\nSomeone accidentally stripped the required `type` key during an edit.\n",
        ),
        (
            ".recension/state.json",
            "{\"migrated_at\": \"2026-11-20T00:00:00Z\", \"concepts\": {\"concepts/escalation.md\": \"Runbook\"}}",
        ),
        ("log.md", "# Bundle Update Log\n"),
    ];

    let p5_files = [
        (
            "manifest.json",
            "{\n  \"semantic_models\": [\n    {\n      \"name\": \"orders\",\n      \"node_relation\": {\"relation_name\": \"analytics.orders\"},\n      \"entities\": [{\"name\": \"order_id\", \"type\": \"primary\", \"expr\": \"order_id\"}],\n      \"dimensions\": [\n        {\"name\": \"channel\", \"type\": \"categorical\", \"expr\": \"channel\"},\n        {\"name\": \"ordered_on\", \"type\": \"time\", \"expr\": \"order_date\"}\n      ],\n      \"measures\": [{\"name\": \"revenue\", \"agg\": \"sum\", \"expr\": \"amount\"}]\n    }\n  ]\n}\n",
        ),
        (
            "live-schema.json",
            "{\n  \"tables\": {\n    \"analytics.orders\": {\n      \"columns\": [\n        {\"name\": \"order_id\", \"type\": \"integer\"},\n        {\"name\": \"channel\", \"type\": \"text\"},\n        {\"name\": \"orderdate\", \"type\": \"date\"}\n      ]\n    }\n  }\n}\n",
        ),
    ];

    let p6_files = [
        (
            "index.md",
            "---\nokf_version: \"0.3\"\ntitle: \"Verified Bundle\"\n---\n\n# Verified Bundle\n\n# concepts\n\n* [SLA Policy](concepts/sla.md)\n",
        ),
        (
            "concepts/index.md",
            "# concepts\n\n* [SLA Policy](sla.md)\n",
        ),
        (
            "concepts/sla.md",
            "---\ntype: Policy\ntitle: \"SLA Policy\"\nstatus: stable\ngenerated:\n  at: \"2026-11-01T00:00:00Z\"\nstale_after: \"2027-06-01\"\nverified:\n  - by: \"human:ops-lead\"\n    at: \"2026-11-05T00:00:00Z\"\n---\n\n99.95% uptime commitment.\n",
        ),
        ("log.md", "# Bundle Update Log\n"),
    ];

    Json::Arr(vec![
        preset_json(
            "example-bundle",
            "1. Example Bundle (examples/bundle)",
            "upkeep",
            "Default 3-concept bundle raising SUPERSESSION DEFECT, STALE, and NO REVIEW DATE.",
            "2026-11-24T00:00:00Z",
            &p1_files,
            "",
        ),
        preset_json(
            "tier-decay",
            "2. Time-Travel Tier Decay",
            "upkeep",
            "Scrub --as-of before and after 2026-09-01 to watch STALE_BUT_STABLE trigger on Net Revenue.",
            "2026-11-24T00:00:00Z",
            &p2_files,
            "",
        ),
        preset_json(
            "index-drift",
            "3. Index Drift & Auto-Heal",
            "upkeep",
            "Click 'Apply & Run Next Pass' to see index.md and concepts/index.md regenerate and close INDEX DRIFT on pass 2.",
            "2026-11-24T00:00:00Z",
            &p3_files,
            "",
        ),
        preset_json(
            "type-guard",
            "4. Type-Stripping Guard",
            "upkeep",
            "Click 'Apply & Run Next Pass' to watch anchorwatch restore stripped `type: Runbook` from .recension/state.json.",
            "2026-11-24T00:00:00Z",
            &p4_files,
            "",
        ),
        preset_json(
            "semantic-drift",
            "5. Semantic Layer Drift Lab",
            "drift",
            "Offline dbt semantic manifest vs live warehouse schema: catches dropped `amount` (AW-DRF-01) and rename `order_date -> orderdate` (AW-DRF-02).",
            "2026-11-24T00:00:00Z",
            &p5_files,
            "manifest.json",
        ),
        preset_json(
            "clean-convergence",
            "6. Clean Convergence",
            "upkeep",
            "Healthy human-reviewed bundle with zero open items and clean convergence.",
            "2026-11-24T00:00:00Z",
            &p6_files,
            "",
        ),
    ])
    .render()
}

fn err_json(msg: &str) -> String {
    Json::obj(vec![
        ("error", Json::Str(msg.to_string())),
        ("ok", Json::Bool(false)),
    ])
    .render()
}

/// Runs an in-memory upkeep pass over a JSON array of `{"path": ..., "content": ...}` files.
#[wasm_bindgen]
pub fn run_upkeep_json(files_json: &str, as_of: &str, apply: bool) -> String {
    let Some(Parsed::Arr(arr)) = parse(files_json) else {
        return err_json("files_json must be a JSON array of {path, content} objects");
    };
    let mut owned: Vec<(String, String)> = Vec::with_capacity(arr.len());
    for entry in arr {
        let Some(path) = entry.get("path").and_then(|v| v.as_str()) else {
            return err_json("each virtual file needs string 'path'");
        };
        let Some(content) = entry.get("content").and_then(|v| v.as_str()) else {
            return err_json("each virtual file needs string 'content'");
        };
        owned.push((path.to_string(), content.to_string()));
    }
    let refs: Vec<(&str, &[u8])> = owned
        .iter()
        .map(|(p, c)| (p.as_str(), c.as_bytes()))
        .collect();
    let mode = if apply { Mode::Apply } else { Mode::DryRun };
    let auditor = PerishablesAuditor {
        execute_attestations: false,
    };
    match run_pass_in_memory(&refs, as_of, &auditor, mode) {
        Ok(outcome) => {
            let mut merged: BTreeMap<String, String> = owned.into_iter().collect();
            for (k, v) in outcome.updated_files {
                merged.insert(k, v);
            }
            let updated_arr: Vec<Json> = merged
                .into_iter()
                .map(|(path, content)| {
                    Json::obj(vec![
                        ("content", Json::Str(content)),
                        ("path", Json::Str(path)),
                    ])
                })
                .collect();
            Json::obj(vec![
                ("markdown", Json::Str(outcome.report.to_markdown())),
                ("ok", Json::Bool(true)),
                ("report_json", Json::Str(outcome.report.to_json())),
                ("updated_files", Json::Arr(updated_arr)),
            ])
            .render()
        }
        Err(err) => err_json(&err),
    }
}

/// Runs an in-memory drift check over definition and live schema texts.
#[wasm_bindgen]
pub fn run_drift_json(
    definitions_name: &str,
    definitions_text: &str,
    live_text: &str,
    prev_queue_json: &str,
    as_of: &str,
) -> String {
    let prev = if prev_queue_json.trim().is_empty() {
        None
    } else {
        Some(prev_queue_json)
    };
    match run_drift_check_in_memory(
        definitions_name,
        definitions_text,
        live_text,
        prev,
        as_of,
        &StubDriftAuditor,
    ) {
        Ok((report, queue_json)) => Json::obj(vec![
            ("markdown", Json::Str(report.to_markdown())),
            ("ok", Json::Bool(true)),
            ("queue_json", Json::Str(queue_json)),
            ("report_json", Json::Str(report.to_json())),
        ])
        .render(),
        Err(err) => err_json(&err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_presets_evaluate_cleanly_in_memory() {
        let presets_raw = presets_json();
        let Parsed::Arr(presets) = parse(&presets_raw).expect("presets json") else {
            panic!("expected presets array");
        };
        assert_eq!(presets.len(), 6);
        for preset in &presets {
            let mode = preset.get("mode").and_then(|v| v.as_str()).unwrap();
            let as_of = preset.get("as_of").and_then(|v| v.as_str()).unwrap();
            let files = preset.get("files").and_then(|v| v.as_arr()).unwrap();
            if mode == "upkeep" {
                let arr: Vec<Json> = files
                    .iter()
                    .map(|f| {
                        Json::obj(vec![
                            (
                                "content",
                                Json::Str(f.get("content").unwrap().as_str().unwrap().to_string()),
                            ),
                            (
                                "path",
                                Json::Str(f.get("path").unwrap().as_str().unwrap().to_string()),
                            ),
                        ])
                    })
                    .collect();
                let res = run_upkeep_json(&Json::Arr(arr).render(), as_of, true);
                let parsed = parse(&res).unwrap();
                assert_eq!(parsed.get("ok"), Some(&Parsed::Bool(true)), "preset failed: {res}");
            } else {
                let defs = files[0].get("content").unwrap().as_str().unwrap();
                let live = files[1].get("content").unwrap().as_str().unwrap();
                let res = run_drift_json("manifest.json", defs, live, "", as_of);
                let parsed = parse(&res).unwrap();
                assert_eq!(parsed.get("ok"), Some(&Parsed::Bool(true)), "drift failed: {res}");
                assert!(res.contains("AW-DRF-01"));
                assert!(res.contains("AW-DRF-02"));
            }
        }
    }

    #[test]
    fn apply_then_next_pass_closes_index_drift_in_memory() {
        let presets_raw = presets_json();
        let Parsed::Arr(presets) = parse(&presets_raw).unwrap() else {
            unreachable!();
        };
        let p3 = &presets[2];
        let as_of = p3.get("as_of").unwrap().as_str().unwrap();
        let files = p3.get("files").unwrap().as_arr().unwrap();
        let arr: Vec<Json> = files
            .iter()
            .map(|f| {
                Json::obj(vec![
                    (
                        "content",
                        Json::Str(f.get("content").unwrap().as_str().unwrap().to_string()),
                    ),
                    (
                        "path",
                        Json::Str(f.get("path").unwrap().as_str().unwrap().to_string()),
                    ),
                ])
            })
            .collect();
        let pass1 = parse(&run_upkeep_json(&Json::Arr(arr).render(), as_of, true)).unwrap();
        let rep1 = pass1.get("report_json").unwrap().as_str().unwrap();
        assert!(rep1.contains("INDEX DRIFT"));

        // Run pass 2 on updated_files: INDEX DRIFT closes!
        let updated = pass1.get("updated_files").unwrap().as_arr().unwrap();
        let arr2: Vec<Json> = updated
            .iter()
            .map(|f| {
                Json::obj(vec![
                    (
                        "content",
                        Json::Str(f.get("content").unwrap().as_str().unwrap().to_string()),
                    ),
                    (
                        "path",
                        Json::Str(f.get("path").unwrap().as_str().unwrap().to_string()),
                    ),
                ])
            })
            .collect();
        let pass2 = parse(&run_upkeep_json(
            &Json::Arr(arr2).render(),
            "2026-11-25T00:00:00Z",
            true,
        ))
        .unwrap();
        let rep2 = pass2.get("report_json").unwrap().as_str().unwrap();
        assert!(!rep2.contains("INDEX DRIFT"), "expected INDEX DRIFT closed: {rep2}");
        assert!(rep2.contains("\"closed\": 2"), "expected 2 closed: {rep2}");
    }
}
