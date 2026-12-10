//! Integration tests for the `notion`, `linear-docs`, and `repo-docs`
//! migrator profiles: provenance citations, Owner/Last checked/Status
//! mapping, honest loss ledgers, determinism, and upkeep compatibility.

use std::path::{Path, PathBuf};

use anchorwatch_core::migrate::{
    Disposition, LinearDocsProfile, NotionProfile, RepoDocsProfile, run_migration,
};
use anchorwatch_core::perishables::PerishablesAuditor;
use anchorwatch_core::queue::PROVENANCE_GAP;
use anchorwatch_core::upkeep::{Mode, run_pass};

fn write_file(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

fn fresh_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("anchorwatch-prof-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn notion_profile_preserves_block_provenance_and_maps_properties() {
    let src = fresh_dir("notion-src");
    let out1 = fresh_dir("notion-out1");
    let out2 = fresh_dir("notion-out2");
    write_file(
        &src,
        "workspace-export.json",
        r#"{
  "results": [
    {
      "object": "page",
      "id": "page-11112222",
      "url": "https://notion.so/page-11112222",
      "last_edited_time": "2026-11-10T09:00:00Z",
      "icon": {"type": "emoji", "emoji": "📘"},
      "comments": [{"id": "c1", "text": "looks good"}],
      "properties": {
        "Title": {"title": [{"plain_text": "Refund Policy"}]},
        "Owner": {"people": [{"name": "Ada Lovelace"}]},
        "Last checked": {"date": {"start": "2026-11-15"}},
        "Status": {"status": {"name": "Approved"}},
        "Tags": {"multi_select": [{"name": "billing"}, {"name": "policy"}]},
        "Department": {"select": {"name": "Support"}}
      },
      "blocks": [
        {"id": "blk-aaaa1111", "type": "heading_2", "text": "Eligibility"},
        {"id": "blk-bbbb2222", "type": "paragraph", "text": "Refunds apply within 30 days."},
        {"id": "blk-cccc3333", "type": "embed", "text": "https://example.com/chart"}
      ]
    }
  ]
}"#,
    );

    let r1 = run_migration(&NotionProfile, &src, &out1, "2026-11-24T00:00:00Z").unwrap();
    let _r2 = run_migration(&NotionProfile, &src, &out2, "2026-11-24T00:00:00Z").unwrap();
    assert!(!r1.gate_failed, "ledger gate failed: {:?}", r1.entries);
    assert!(r1.reconciliation_ok);
    assert_eq!(r1.concepts_written, 1);
    assert!(
        r1.entries
            .iter()
            .any(|e| e.disposition == Disposition::Approximated)
    );
    assert!(
        r1.entries
            .iter()
            .any(|e| e.disposition == Disposition::Excluded)
    );

    let concept_path = out1.join("notion/refund-policy-page1111.md");
    let text = std::fs::read_to_string(&concept_path).unwrap();
    assert_eq!(
        text,
        std::fs::read_to_string(out2.join("notion/refund-policy-page1111.md")).unwrap()
    );
    assert!(text.contains("owner: \"Ada Lovelace\""));
    assert!(text.contains("status: \"stable\""));
    assert!(text.contains("by: \"human:ada-lovelace\""));
    assert!(text.contains("at: \"2026-11-15T00:00:00Z\""));
    assert!(text.contains("x-notion-department: \"Support\""));
    assert!(text.contains("notion://page/page-11112222/block/blk-aaaa1111"));
    assert!(text.contains("[^b-blkaaaa1-0]"));

    let upkeep = run_pass(
        &out1,
        "2026-11-24T00:00:00Z",
        &PerishablesAuditor::default(),
        Mode::DryRun,
    )
    .unwrap();
    assert!(
        !upkeep.queue.iter().any(|i| i.reason == PROVENANCE_GAP),
        "unexpected provenance gaps: {:?}",
        upkeep.queue
    );
}

#[test]
fn linear_docs_profile_preserves_provenance_and_passes_upkeep() {
    let src = fresh_dir("linear-src");
    let out = fresh_dir("linear-out");
    write_file(
        &src,
        "documents.json",
        r##"{
  "documents": [
    {
      "id": "doc-99887766",
      "slugId": "incident-runbook",
      "title": "Incident Runbook",
      "url": "https://linear.app/acme/document/incident-runbook-99887766",
      "updatedAt": "2026-11-05T12:00:00Z",
      "lastChecked": "2026-11-12T08:30:00Z",
      "status": "draft",
      "owner": {"name": "Grace Hopper"},
      "team": {"name": "Platform"},
      "labels": [{"name": "ops"}],
      "comments": [{"id": "cm1", "body": "Update step 3"}],
      "content": "# Incident Runbook\n\nEscalate SEV-1 pages within 5 minutes."
    }
  ]
}"##,
    );

    let report = run_migration(&LinearDocsProfile, &src, &out, "2026-11-24T00:00:00Z").unwrap();
    assert!(!report.gate_failed, "ledger failed: {:?}", report.entries);
    assert_eq!(report.concepts_written, 1);

    let text = std::fs::read_to_string(out.join("linear/incident-runbook-doc99887.md")).unwrap();
    assert!(text.contains("owner: \"Grace Hopper\""));
    assert!(text.contains("status: \"draft\""));
    assert!(text.contains("by: \"human:grace-hopper\""));
    assert!(text.contains("at: \"2026-11-12T08:30:00Z\""));
    assert!(text.contains("x-linear-team: \"Platform\""));
    assert!(text.contains("[^doc-doc99887]"));

    let upkeep = run_pass(
        &out,
        "2026-11-24T00:00:00Z",
        &PerishablesAuditor::default(),
        Mode::DryRun,
    )
    .unwrap();
    assert!(!upkeep.queue.iter().any(|i| i.reason == PROVENANCE_GAP));
}

#[test]
fn repo_docs_profile_hashes_sources_and_maps_frontmatter() {
    let src = fresh_dir("repo-src");
    let out = fresh_dir("repo-out");
    write_file(
        &src,
        "runbooks/deploy.md",
        "---\ntitle: \"Deploy Guide\"\nowner: \"Platform Team\"\nlast_checked: \"2026-11-18\"\nstatus: \"stable\"\ncustom_tier: \"gold\"\n---\n\n# Deploy Guide\n\nSee [rollback](rollback.md) for recovery.\n",
    );
    write_file(
        &src,
        "runbooks/rollback.md",
        "# Rollback Guide\n\nRevert the release tag.\n",
    );
    write_file(&src, "diagrams/arch.txt", "box -> arrow -> box\n");

    let report = run_migration(&RepoDocsProfile, &src, &out, "2026-11-24T00:00:00Z").unwrap();
    assert!(!report.gate_failed, "ledger failed: {:?}", report.entries);
    assert_eq!(report.concepts_written, 2);
    assert!(out.join("diagrams/arch.txt").is_file());

    let text = std::fs::read_to_string(out.join("runbooks/deploy.md")).unwrap();
    assert!(text.contains("owner: \"Platform Team\""));
    assert!(text.contains("x-repo-custom-tier: \"gold\""));
    assert!(text.contains("resource: \"repo://runbooks/deploy.md\""));
    assert!(text.contains("[^src]"));

    let upkeep = run_pass(
        &out,
        "2026-11-24T00:00:00Z",
        &PerishablesAuditor::default(),
        Mode::DryRun,
    )
    .unwrap();
    assert!(!upkeep.queue.iter().any(|i| i.reason == PROVENANCE_GAP));
}
