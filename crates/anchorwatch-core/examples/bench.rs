//! Deterministic release-mode microbenchmarks for `anchorwatch-core`.
//!
//! Run with: `cargo run --release --locked -p anchorwatch-core --example bench`

use std::hint::black_box;
use std::path::PathBuf;
use std::time::Instant;

use anchorwatch_core::bundle::Bundle;
use anchorwatch_core::drift::{
    StubDriftAuditor, load_json_definitions, load_live_schema, load_yaml_definitions,
};
use anchorwatch_core::migrate::{OkfNativeProfile, run_migration};
use anchorwatch_core::perishables::PerishablesAuditor;
use anchorwatch_core::upkeep::{Mode, run_pass};

const DBT_MANIFEST: &str = r#"{
  "semantic_models": [
    {
      "name": "orders",
      "node_relation": {"relation_name": "analytics.orders"},
      "entities": [{"name": "order_id", "type": "primary", "expr": "order_id"}],
      "dimensions": [
        {"name": "channel", "type": "categorical", "expr": "channel"},
        {"name": "ordered_on", "type": "time", "expr": "order_date"}
      ],
      "measures": [{"name": "revenue", "agg": "sum", "expr": "amount"}]
    }
  ]
}"#;

const SNOWFLAKE_VIEW: &str = r#"
name: sales_view
tables:
  - name: orders
    base_table:
      database: analytics
      schema: core
      table: orders
    dimensions:
      - name: order_date
        expr: order_date
        data_type: DATE
    measures:
      - name: revenue
        expr: amount
        data_type: NUMBER
"#;

const LIVE_SCHEMA: &str = r#"{
  "tables": {
    "analytics.orders": {
      "columns": [
        {"name": "order_id", "type": "integer"},
        {"name": "channel", "type": "text"},
        {"name": "orderdate", "type": "date"}
      ]
    },
    "analytics.core.orders": {
      "columns": [
        {"name": "order_date", "type": "DATE"},
        {"name": "amount", "type": "TEXT"}
      ]
    }
  }
}"#;

fn bench<F: FnMut()>(name: &str, iters: usize, mut f: F) {
    for _ in 0..5 {
        f();
    }
    let start = Instant::now();
    for _ in 0..iters {
        f();
    }
    let elapsed = start.elapsed();
    let ns_per_op = elapsed.as_nanos() / (iters as u128);
    let ops_per_sec = if elapsed.as_secs_f64() > 0.0 {
        (iters as f64) / elapsed.as_secs_f64()
    } else {
        0.0
    };
    println!(
        "{name:<42} {:>8} ns/op  {:>10.0} ops/s",
        ns_per_op, ops_per_sec
    );
}

fn main() {
    let example_bundle = PathBuf::from("examples/bundle");
    let bundle = Bundle::load(&example_bundle).expect("examples/bundle loads");
    let auditor = PerishablesAuditor::default();
    let live = load_live_schema(LIVE_SCHEMA, "live.json", "h".repeat(64)).expect("live schema");
    let dbt =
        load_json_definitions(DBT_MANIFEST, "manifest.json", "h".repeat(64)).expect("dbt manifest");

    println!(
        "anchorwatch {} deterministic benchmarks",
        anchorwatch_core::CONTRACT_VERSION
    );
    println!(
        "{:<42} {:>14}  {:>16}",
        "Operation", "Latency", "Throughput"
    );
    println!("{}", "-".repeat(76));

    bench("bundle::snapshot_hash (3 concepts)", 2000, || {
        black_box(bundle.snapshot_hash());
    });

    bench("drift::dbt_audit (in-memory)", 5000, || {
        let _ = black_box(anchorwatch_core::drift::DriftAuditor::audit(
            &StubDriftAuditor,
            &dbt,
            &live,
        ));
    });

    bench("drift::snowflake_yaml_parse_and_audit", 2000, || {
        let defs = load_yaml_definitions(SNOWFLAKE_VIEW, "view.yaml", "h".repeat(64)).unwrap();
        let _ = black_box(anchorwatch_core::drift::DriftAuditor::audit(
            &StubDriftAuditor,
            &defs,
            &live,
        ));
    });

    bench("upkeep::run_pass (examples/bundle)", 200, || {
        let rep = run_pass(
            &example_bundle,
            "2026-11-24T00:00:00Z",
            &auditor,
            Mode::DryRun,
        )
        .unwrap();
        black_box(rep.run_id);
    });

    let mig_tmp =
        std::env::temp_dir().join(format!("anchorwatch-bench-mig-{}", std::process::id()));
    let mut counter = 0usize;
    bench("migrate::okf_native (examples/bundle)", 50, || {
        counter += 1;
        let out = mig_tmp.join(format!("run-{counter}"));
        let rep = run_migration(
            &OkfNativeProfile,
            &example_bundle,
            &out,
            "2026-11-24T00:00:00Z",
        )
        .unwrap();
        let _ = std::fs::remove_dir_all(&out);
        black_box(rep.run_id);
    });
    let _ = std::fs::remove_dir_all(&mig_tmp);
}
