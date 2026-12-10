//! The re-verification queue.
//!
//! The queue is the pass's main output for a reviewer (person or
//! agent). It lives in the bundle as a Markdown file with a
//! versioned JSON twin under the bundle's `.recension` directory,
//! the engine's own state home, where bundle validators and the
//! concept inventory do not read. Items carry a stable identifier,
//! a reason from a fixed vocabulary, the concept id, source path
//! and content hash, the evidence values behind the item, the runs
//! that first raised and last confirmed it, and a state. The engine
//! moves an item to done only on observed evidence (dropping it on
//! the next pass); a reviewer (person or agent) moves it to waived,
//! with the waiver recorded in the queue file itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::json::{Json, Parsed, parse};
use crate::sha256::sha256_hex;

/// The schema version emitted on standalone queue JSON files and reports.
pub const QUEUE_SCHEMA_VERSION: &str = "1";

/// Computes a deterministic, stable item identifier from `(concept, reason)`
/// so a reviewer or Librarian agent can track one condition across passes.
pub fn stable_item_id(concept: &str, reason: &str) -> String {
    format!(
        "qi-{}",
        &sha256_hex(format!("{concept}|{reason}").as_bytes())[..12]
    )
}

/// Normalizes a concept path to its bundle-relative concept identifier without `.md`.
pub fn normalize_concept_id(concept: &str) -> String {
    concept.strip_suffix(".md").unwrap_or(concept).to_string()
}

/// Writes one of the engine's own state files durably: the
/// content lands in a sibling temporary first and is renamed
/// over the target, so a reader, including the next pass after
/// a crash, sees the old file whole or the new file whole and
/// never a torn one. The state files are the engine's memory
/// across passes, and a torn queue would forget what a human
/// did to it, a waiver above all. Bundle content files are not
/// written this way; they are the user's, and the queue is what
/// records their state.
pub(crate) fn write_durably(path: &Path, content: &str) -> std::io::Result<()> {
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    std::fs::write(&tmp, content)?;
    if let Err(error) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(())
}

/// Renders an item's evidence pairs as a JSON object. A key an
/// item carries more than once, as the claim registry's
/// aggregated item carries one kind pair per direction it
/// failed, keeps every value, joined in the order the pairs
/// stand, so the rendered item names everything it was raised
/// for. A key carried once renders exactly as it did before.
pub(crate) fn evidence_json(evidence: &[(String, String)]) -> Json {
    let mut map: BTreeMap<String, Json> = BTreeMap::new();
    for (key, value) in evidence {
        match map.get_mut(key) {
            Some(Json::Str(joined)) => {
                joined.push_str(", ");
                joined.push_str(value);
            }
            _ => {
                map.insert(key.clone(), Json::Str(value.clone()));
            }
        }
    }
    Json::Obj(map)
}

/// Reason code for a passed `stale_after`.
pub const STALE: &str = "STALE";
/// Reason code for a verification that predates the last change.
pub const LAPSED_VERIFICATION: &str = "LAPSED VERIFICATION";
/// Reason code for a recomputed tier lower than the last recorded tier.
pub const TIER_DROP: &str = "TIER DROP";
/// Reason code for a verification event that cannot be judged,
/// lacking an actor or a parseable timestamp, so the concept's
/// recorded verification misstates its state. The name mirrors the
/// auditor's own finding label, adopted by amendment in the
/// convergence round on the same precedent as DEFINITION DRIFT.
pub const MALFORMED_VERIFICATION: &str = "MALFORMED VERIFICATION";
/// Reason code for an attested computation whose claimed result
/// does not recompute, or whose claim no computation can support.
/// The name mirrors the auditor's own finding family, adopted by
/// amendment alongside MALFORMED VERIFICATION, and it gained its
/// producer in the attestation follow-on round.
pub const ATTESTATION_DEFECT: &str = "ATTESTATION DEFECT";
/// Reason code for a supersession chain problem or proposal.
pub const SUPERSESSION_DEFECT: &str = "SUPERSESSION DEFECT";
/// Reason code for a missing or unresolvable source.
pub const PROVENANCE_GAP: &str = "PROVENANCE GAP";
/// Reason code for a concept with no `stale_after` at all.
pub const NO_REVIEW_DATE: &str = "NO REVIEW DATE";
/// Reason code for a concept that lost its `type` key.
pub const TYPE_MISSING: &str = "TYPE MISSING";
/// Reason code for an index that no longer matches its directory.
pub const INDEX_DRIFT: &str = "INDEX DRIFT";
/// Reason code for a semantic-layer definition that references a
/// column the live schema no longer carries, or carries changed.
/// The name is the working vocabulary of the cross-ecosystem
/// grading programme, settled jointly with the trust auditor's
/// design record; it changes by amendment, never silently.
pub const DEFINITION_DRIFT: &str = "DEFINITION DRIFT";

/// A generated claim registry has drifted from the bundle it
/// indexes: an entry names a concept the bundle no longer carries,
/// an entry's supersession edge names a claim the registry does
/// not hold, or a claim id appears twice. The registry is the
/// product seat's artefact; the engine checks it as found and
/// does not adopt its convention as a general format rule.
pub const REGISTRY_DRIFT: &str = "REGISTRY DRIFT";

/// The state of one queue item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueState {
    /// Raised and not yet worked.
    Open,
    /// Claimed by a human or agent.
    Claimed,
    /// Closed on evidence observed by a pass.
    Done,
    /// Waived by a human or agent, recorded in the queue file.
    Waived,
}

impl QueueState {
    /// The state name as stored in the queue file.
    pub fn as_str(&self) -> &'static str {
        match self {
            QueueState::Open => "open",
            QueueState::Claimed => "claimed",
            QueueState::Done => "done",
            QueueState::Waived => "waived",
        }
    }

    /// Parses a stored state name.
    pub fn from_name(name: &str) -> Option<QueueState> {
        match name {
            "open" => Some(QueueState::Open),
            "claimed" => Some(QueueState::Claimed),
            "done" => Some(QueueState::Done),
            "waived" => Some(QueueState::Waived),
            _ => None,
        }
    }
}

/// One re-verification queue item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueItem {
    /// Stable identifier derived deterministically from `(concept, reason)`.
    pub id: String,
    /// The concept (or artifact) the item is about, as a bundle-relative path.
    pub concept: String,
    /// Normalized concept identifier without the trailing `.md` suffix.
    pub concept_id: String,
    /// Source file path associated with the queued item.
    pub source_path: String,
    /// Hex SHA-256 hash of the source file bytes when known.
    pub source_hash: String,
    /// A reason code from the fixed vocabulary above.
    pub reason: String,
    /// Evidence values from the bundle, as name and value pairs.
    pub evidence: Vec<(String, String)>,
    /// The run that first raised the item.
    pub first_raised: String,
    /// The run that most recently confirmed the item still holds.
    pub last_confirmed: String,
    /// The item's state.
    pub state: QueueState,
    /// Priority class from the pass's deterministic ordering.
    /// Zero is worked first.
    pub priority: u8,
}

impl QueueItem {
    /// Creates an open item raised by `run_id`.
    pub fn new(
        concept: String,
        reason: &str,
        evidence: Vec<(String, String)>,
        run_id: &str,
    ) -> QueueItem {
        let id = stable_item_id(&concept, reason);
        let concept_id = normalize_concept_id(&concept);
        QueueItem {
            id,
            concept,
            concept_id,
            source_path: String::new(),
            source_hash: String::new(),
            reason: reason.to_string(),
            evidence,
            first_raised: run_id.to_string(),
            last_confirmed: run_id.to_string(),
            state: QueueState::Open,
            priority: 2,
        }
    }
}

/// Renders one queue item in the canonical JSON shape.
pub fn queue_item_json(item: &QueueItem) -> Json {
    Json::obj(vec![
        ("concept", Json::Str(item.concept.clone())),
        ("concept_id", Json::Str(item.concept_id.clone())),
        ("evidence", evidence_json(&item.evidence)),
        ("first_raised", Json::Str(item.first_raised.clone())),
        ("id", Json::Str(item.id.clone())),
        ("last_confirmed", Json::Str(item.last_confirmed.clone())),
        ("priority", Json::Int(item.priority as i64)),
        ("reason", Json::Str(item.reason.clone())),
        ("source_hash", Json::Str(item.source_hash.clone())),
        ("source_path", Json::Str(item.source_path.clone())),
        ("state", Json::Str(item.state.as_str().to_string())),
    ])
}

/// Renders a versioned standalone queue document (`schema_version = "1"`).
pub fn render_queue_json(as_of: &str, run_id: &str, items: &[QueueItem]) -> String {
    Json::obj(vec![
        ("as_of", Json::Str(as_of.to_string())),
        (
            "items",
            Json::Arr(items.iter().map(queue_item_json).collect()),
        ),
        ("run_id", Json::Str(run_id.to_string())),
        (
            "schema_version",
            Json::Str(QUEUE_SCHEMA_VERSION.to_string()),
        ),
    ])
    .render()
}

/// Renders a standalone queue document as Markdown.
pub fn render_queue_markdown(as_of: &str, run_id: &str, items: &[QueueItem]) -> String {
    let mut out = if run_id.is_empty() {
        "# Re-verification queue\n\nNo recorded pass yet.\n".to_string()
    } else {
        format!("# Re-verification queue\n\nPass {run_id}, as of {as_of}.\n")
    };
    if items.is_empty() {
        out.push_str("\nNo open items.\n");
        return out;
    }
    for item in items {
        let evidence: Vec<String> = item
            .evidence
            .iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect();
        out.push_str(&format!(
            "\n- {} on {} ({}): {}",
            item.reason,
            item.concept,
            item.state.as_str(),
            evidence.join(", ")
        ));
    }
    out.push('\n');
    out
}

/// Reads a persisted queue JSON from a bundle root, drift state directory, or file path,
/// returning versioned JSON (or Markdown when `as_markdown` is true).
pub fn inspect_queue_file(target: &Path, as_markdown: bool) -> Result<String, String> {
    if !target.exists() {
        return Err(format!("queue path does not exist: {}", target.display()));
    }
    let queue_path = if target.is_file() {
        Some(target.to_path_buf())
    } else {
        [
            target.join(".recension").join("queue.json"),
            target.join("upkeep").join("queue.json"),
            target.join("drift-queue.json"),
        ]
        .into_iter()
        .find(|p| p.is_file())
    };
    let Some(path) = queue_path else {
        return Ok(if as_markdown {
            render_queue_markdown("", "", &[])
        } else {
            render_queue_json("", "", &[])
        });
    };
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("cannot read queue at {}: {e}", path.display()))?;
    let parsed =
        parse(&text).ok_or_else(|| format!("queue JSON is malformed at {}", path.display()))?;
    let as_of = parsed
        .get("as_of")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let run_id = parsed
        .get("run_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let mut items = Vec::new();
    if let Some(entries) = parsed.get("items").and_then(|v| v.as_arr()) {
        for entry in entries {
            let (Some(concept), Some(reason)) = (
                entry.get("concept").and_then(|v| v.as_str()),
                entry.get("reason").and_then(|v| v.as_str()),
            ) else {
                continue;
            };
            let mut item = QueueItem::new(concept.to_string(), reason, Vec::new(), &run_id);
            if let Some(id) = entry.get("id").and_then(|v| v.as_str())
                && !id.is_empty()
            {
                item.id = id.to_string();
            }
            if let Some(cid) = entry.get("concept_id").and_then(|v| v.as_str())
                && !cid.is_empty()
            {
                item.concept_id = cid.to_string();
            }
            if let Some(sp) = entry.get("source_path").and_then(|v| v.as_str()) {
                item.source_path = sp.to_string();
            }
            if let Some(sh) = entry.get("source_hash").and_then(|v| v.as_str()) {
                item.source_hash = sh.to_string();
            }
            if let Some(fr) = entry.get("first_raised").and_then(|v| v.as_str()) {
                item.first_raised = fr.to_string();
            }
            if let Some(lc) = entry.get("last_confirmed").and_then(|v| v.as_str()) {
                item.last_confirmed = lc.to_string();
            }
            if let Some(Parsed::Num(p)) = entry.get("priority")
                && let Ok(val) = p.parse::<u8>()
            {
                item.priority = val;
            }
            if let Some(state) = entry
                .get("state")
                .and_then(|v| v.as_str())
                .and_then(QueueState::from_name)
            {
                item.state = state;
            }
            if let Some(ev_map) = entry.get("evidence").and_then(|v| v.as_obj()) {
                for (k, v) in ev_map {
                    if let Some(s) = v.as_str() {
                        item.evidence.push((k.clone(), s.to_string()));
                    }
                }
            }
            items.push(item);
        }
    }
    sort_queue(&mut items);
    Ok(if as_markdown {
        render_queue_markdown(&as_of, &run_id, &items)
    } else {
        render_queue_json(&as_of, &run_id, &items)
    })
}

/// Sorts items into the pass's deterministic work order: priority
/// class first, then concept path, then reason code.
pub fn sort_queue(items: &mut [QueueItem]) {
    items.sort_by(|a, b| {
        a.priority
            .cmp(&b.priority)
            .then_with(|| a.concept.cmp(&b.concept))
            .then_with(|| a.reason.cmp(&b.reason))
    });
}

#[cfg(test)]
mod tests {
    use super::write_durably;

    #[test]
    fn a_durable_write_lands_exactly_and_leaves_no_temporary() {
        let dir = std::env::temp_dir().join(format!("anchorwatch-durable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("queue.json");
        write_durably(&path, "{\"items\": []}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"items\": []}");
        // A second write replaces the first whole.
        write_durably(&path, "{\"items\": [1]}").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{\"items\": [1]}");
        let names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(names, vec!["queue.json".to_string()]);
    }

    #[test]
    fn a_durable_write_into_a_missing_directory_fails_by_name() {
        let path = std::env::temp_dir()
            .join(format!(
                "anchorwatch-durable-missing-{}",
                std::process::id()
            ))
            .join("nope")
            .join("queue.json");
        assert!(write_durably(&path, "x").is_err());
        assert!(!path.exists());
    }
}
