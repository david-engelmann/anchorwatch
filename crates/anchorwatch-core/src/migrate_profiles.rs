//! Additional migrator profiles for Notion exports, Linear Documents
//! exports, and repository Markdown documentation trees.
//!
//! Each profile implements [`Profile`] using only the workspace core
//! primitives (zero external dependencies), maps `Owner`, `Last checked`,
//! and `Status` into OKF v0.3 fields, preserves block/document/file
//! provenance via `sources` entries and footnote citations, and accounts
//! for every construct found in the run's honest loss ledger.

use std::collections::BTreeSet;
use std::path::Path;

use crate::json::{Parsed, parse};
use crate::migrate::{
    AssetFile, ConstructClass, ConvertedConcept, Disposition, LedgerDraft, Profile, ProfileOutcome,
    collect_files, format_timestamp, modified_at, quoted, slugify, split_spans,
};
use crate::sha256::sha256_hex;
use crate::time::parse_timestamp;

/// Converts a Notion API JSON export (pages, blocks, and database rows)
/// into an OKF v0.3 bundle with block-level provenance citations.
pub struct NotionProfile;

/// Converts a Linear Documents API JSON export into an OKF v0.3 bundle
/// with document provenance citations and owner/verification mapping.
pub struct LinearDocsProfile;

/// Converts a repository Markdown documentation tree into an OKF v0.3
/// bundle with SHA-256 source provenance and frontmatter mapping.
pub struct RepoDocsProfile;

fn normalize_okf_status(raw: &str) -> &'static str {
    let lower = raw.trim().to_ascii_lowercase();
    match lower.as_str() {
        "deprecated" | "archived" | "retired" | "obsolete" | "superseded" => "deprecated",
        "draft" | "wip" | "in_progress" | "in progress" | "triage" | "backlog" | "todo" => "draft",
        _ => "stable",
    }
}

fn normalize_actor(raw: Option<&str>) -> String {
    let Some(raw) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return "process:import".to_string();
    };
    if raw.starts_with("human:") || raw.starts_with("process:") || raw.starts_with("team:") {
        return raw.to_string();
    }
    let slug = slugify(raw);
    if slug.is_empty() {
        "process:import".to_string()
    } else {
        format!("human:{slug}")
    }
}

fn normalize_timestamp(raw: &str) -> Option<String> {
    parse_timestamp(raw).map(format_timestamp)
}

fn short_id(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    if clean.len() >= 8 {
        clean[..8].to_string()
    } else if !clean.is_empty() {
        clean
    } else {
        sha256_hex(raw.as_bytes())[..8].to_string()
    }
}

fn push_pair(
    classes: &mut Vec<ConstructClass>,
    drafts: &mut Vec<LedgerDraft>,
    count: usize,
    draft: LedgerDraft,
) {
    if count > 0 {
        classes.push(ConstructClass {
            name: draft.construct.clone(),
            count,
        });
        drafts.push(draft);
    }
}

struct ConceptDraft<'a> {
    concept_type: &'a str,
    title: &'a str,
    status: &'a str,
    owner: Option<&'a str>,
    generated_at: &'a str,
    verified: Option<(&'a str, &'a str)>,
    tags: &'a [String],
    sources: &'a [(String, String, Option<String>)],
    extensions: &'a [(String, String)],
    body: &'a str,
}

fn render_frontmatter_and_body(draft: &ConceptDraft<'_>) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("type: {}\n", quoted(draft.concept_type)));
    out.push_str(&format!("title: {}\n", quoted(draft.title)));
    out.push_str(&format!("status: {}\n", quoted(draft.status)));
    if let Some(owner) = draft.owner.map(str::trim).filter(|s| !s.is_empty()) {
        out.push_str(&format!("owner: {}\n", quoted(owner)));
    }
    if !draft.tags.is_empty() {
        let joined: Vec<String> = draft.tags.iter().map(|t| quoted(t)).collect();
        out.push_str(&format!("tags: [{}]\n", joined.join(", ")));
    }
    out.push_str(&format!(
        "generated: {{ by: \"anchorwatch\", at: {} }}\n",
        quoted(draft.generated_at)
    ));
    if let Some((by, at)) = draft.verified {
        out.push_str("verified:\n");
        out.push_str(&format!("  - by: {}\n    at: {}\n", quoted(by), quoted(at)));
    }
    if !draft.sources.is_empty() {
        out.push_str("sources:\n");
        for (id, resource, sha) in draft.sources {
            out.push_str(&format!(
                "  - id: {}\n    resource: {}\n",
                quoted(id),
                quoted(resource)
            ));
            if let Some(digest) = sha {
                out.push_str(&format!(
                    "    sha256: {}\n    content_hash: {}\n",
                    quoted(digest),
                    quoted(digest)
                ));
            }
        }
    }
    for (k, v) in draft.extensions {
        out.push_str(&format!("{k}: {}\n", quoted(v)));
    }
    out.push_str("---\n\n");
    out.push_str(draft.body.trim_end());
    out.push('\n');
    out
}

fn collect_rich_text(val: &Parsed) -> String {
    match val {
        Parsed::Str(s) => s.clone(),
        Parsed::Arr(items) => items
            .iter()
            .filter_map(|item| {
                item.get("plain_text")
                    .and_then(|v| v.as_str())
                    .or_else(|| {
                        item.get("text")
                            .and_then(|t| t.get("content"))
                            .and_then(|v| v.as_str())
                    })
                    .or_else(|| item.as_str())
            })
            .collect::<Vec<_>>()
            .join(""),
        Parsed::Obj(map) => {
            if let Some(s) = map.get("plain_text").and_then(|v| v.as_str()) {
                return s.to_string();
            }
            if let Some(arr) = map.get("rich_text").or_else(|| map.get("title")) {
                return collect_rich_text(arr);
            }
            if let Some(s) = map.get("name").and_then(|v| v.as_str()) {
                return s.to_string();
            }
            if let Some(s) = map.get("start").and_then(|v| v.as_str()) {
                return s.to_string();
            }
            if let Some(s) = map.get("content").and_then(|v| v.as_str()) {
                return s.to_string();
            }
            String::new()
        }
        _ => String::new(),
    }
}

fn extract_notion_property(prop: &Parsed) -> String {
    if let Some(s) = prop.as_str() {
        return s.trim().to_string();
    }
    if let Some(b) = match prop {
        Parsed::Bool(v) => Some(*v),
        _ => None,
    } {
        return b.to_string();
    }
    if let Some(n) = match prop {
        Parsed::Num(v) => Some(v.clone()),
        _ => None,
    } {
        return n;
    }
    let Some(map) = prop.as_obj() else {
        return collect_rich_text(prop);
    };
    if let Some(title) = map.get("title") {
        let s = collect_rich_text(title);
        if !s.is_empty() {
            return s;
        }
    }
    if let Some(rt) = map.get("rich_text") {
        let s = collect_rich_text(rt);
        if !s.is_empty() {
            return s;
        }
    }
    if let Some(people) = map.get("people").and_then(|v| v.as_arr()) {
        let names: Vec<String> = people
            .iter()
            .filter_map(|p| {
                p.get("name")
                    .and_then(|v| v.as_str())
                    .or_else(|| p.get("email").and_then(|v| v.as_str()))
                    .or_else(|| p.get("id").and_then(|v| v.as_str()))
                    .map(str::to_string)
            })
            .collect();
        if !names.is_empty() {
            return names.join(", ");
        }
    }
    if let Some(sel) = map
        .get("status")
        .or_else(|| map.get("select"))
        .and_then(|v| v.get("name"))
        .and_then(|v| v.as_str())
    {
        return sel.to_string();
    }
    if let Some(date) = map
        .get("date")
        .and_then(|v| v.get("start"))
        .and_then(|v| v.as_str())
    {
        return date.to_string();
    }
    if let Some(email) = map.get("email").and_then(|v| v.as_str()) {
        return email.to_string();
    }
    if let Some(url) = map.get("url").and_then(|v| v.as_str()) {
        return url.to_string();
    }
    if let Some(multi) = map.get("multi_select").and_then(|v| v.as_arr()) {
        let tags: Vec<String> = multi
            .iter()
            .filter_map(|t| t.get("name").and_then(|v| v.as_str()).map(str::to_string))
            .collect();
        return tags.join(", ");
    }
    collect_rich_text(prop)
}

fn gather_notion_pages<'a>(root: &'a Parsed, out: &mut Vec<&'a Parsed>) {
    if let Some(arr) = root.as_arr() {
        for item in arr {
            gather_notion_pages(item, out);
        }
        return;
    }
    let Some(obj) = root.as_obj() else {
        return;
    };
    if obj.get("object").and_then(|v| v.as_str()) == Some("page") {
        out.push(root);
        return;
    }
    for key in ["pages", "results", "rows"] {
        if let Some(arr) = obj.get(key).and_then(|v| v.as_arr()) {
            for item in arr {
                if item.as_obj().is_some() {
                    let obj_kind = item.get("object").and_then(|v| v.as_str());
                    if obj_kind == Some("database") {
                        gather_notion_pages(item, out);
                    } else {
                        out.push(item);
                    }
                }
            }
        }
    }
    if let Some(dbs) = obj.get("databases").and_then(|v| v.as_arr()) {
        for db in dbs {
            gather_notion_pages(db, out);
        }
    }
}

#[derive(Default)]
struct NotionStats {
    pages: usize,
    blocks: usize,
    mapped_props: usize,
    extension_props: usize,
    approximated_blocks: usize,
    excluded_items: usize,
}

impl Profile for NotionProfile {
    fn name(&self) -> &str {
        "notion"
    }

    fn convert_tree(&self, source: &Path, as_of: &str) -> Result<ProfileOutcome, String> {
        let mut files = Vec::new();
        collect_files(source, source, &mut files);
        files.sort();

        let mut concepts = Vec::new();
        let mut assets = Vec::new();
        let mut stats = NotionStats::default();
        let mut used_paths: BTreeSet<String> = BTreeSet::new();

        for rel in &files {
            if rel.split('/').any(|s| s.starts_with('.')) {
                continue;
            }
            let path = source.join(rel);
            if !rel.ends_with(".json") {
                let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
                assets.push(AssetFile {
                    relpath: rel.clone(),
                    bytes,
                });
                continue;
            }
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
            let parsed = parse(&text).ok_or_else(|| format!("invalid Notion JSON in {rel}"))?;
            let mut pages = Vec::new();
            gather_notion_pages(&parsed, &mut pages);
            for (idx, page) in pages.into_iter().enumerate() {
                stats.pages += 1;
                let page_id = page
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{rel}-{idx}"));
                let page_short = short_id(&page_id);
                let page_url = page
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("notion://page/{page_id}"));

                let mut title = page
                    .get("title")
                    .map(collect_rich_text)
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Notion page {page_short}"));
                let mut owner: Option<String> = None;
                let mut last_checked: Option<String> = None;
                let mut status = "stable".to_string();
                let mut tags: Vec<String> = Vec::new();
                let mut extensions: Vec<(String, String)> = Vec::new();

                if let Some(props) = page.get("properties").and_then(|v| v.as_obj()) {
                    for (k, prop) in props {
                        let lower = k.trim().to_ascii_lowercase();
                        let val = extract_notion_property(prop);
                        if val.is_empty() {
                            continue;
                        }
                        if lower == "title" || lower == "name" {
                            title = val;
                        } else if lower == "owner" {
                            owner = Some(val);
                            stats.mapped_props += 1;
                        } else if lower == "last checked" || lower == "last_checked" {
                            if let Some(ts) = normalize_timestamp(&val) {
                                last_checked = Some(ts);
                                stats.mapped_props += 1;
                            } else {
                                extensions.push((format!("x-notion-{}", slugify(k)), val));
                                stats.extension_props += 1;
                            }
                        } else if lower == "status" {
                            status = normalize_okf_status(&val).to_string();
                            stats.mapped_props += 1;
                        } else if lower == "tags" {
                            tags = val
                                .split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(str::to_string)
                                .collect();
                            stats.mapped_props += 1;
                        } else {
                            let slug = slugify(k);
                            if !slug.is_empty() {
                                extensions.push((format!("x-notion-{slug}"), val));
                                stats.extension_props += 1;
                            }
                        }
                    }
                }

                if page.get("icon").is_some() {
                    stats.excluded_items += 1;
                }
                if page.get("cover").is_some() {
                    stats.excluded_items += 1;
                }
                if let Some(comments) = page.get("comments").and_then(|v| v.as_arr()) {
                    stats.excluded_items += comments.len();
                }

                let generated_at = page
                    .get("last_edited_time")
                    .or_else(|| page.get("created_time"))
                    .and_then(|v| v.as_str())
                    .and_then(normalize_timestamp)
                    .unwrap_or_else(|| as_of.to_string());

                let actor = normalize_actor(owner.as_deref());
                let verified = last_checked.as_deref().map(|ts| (actor.as_str(), ts));

                let mut sources = vec![(format!("page-{page_short}"), page_url.clone(), None)];
                let mut body = format!("# {title} [^page-{page_short}]\n\n");
                let mut footnotes = vec![format!("[^page-{page_short}]: Notion page {page_id}")];

                if let Some(blocks) = page
                    .get("blocks")
                    .or_else(|| page.get("children"))
                    .and_then(|v| v.as_arr())
                {
                    for (b_idx, block) in blocks.iter().enumerate() {
                        stats.blocks += 1;
                        let block_id = block
                            .get("id")
                            .and_then(|v| v.as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| format!("{page_short}-b{b_idx}"));
                        let b_short = short_id(&block_id);
                        let cite_id = format!("b-{b_short}-{b_idx}");
                        sources.push((
                            cite_id.clone(),
                            format!("notion://page/{page_id}/block/{block_id}"),
                            None,
                        ));
                        footnotes.push(format!("[^b-{b_short}-{b_idx}]: Notion block {block_id}"));

                        let btype = block
                            .get("type")
                            .and_then(|v| v.as_str())
                            .unwrap_or("paragraph");
                        let text_val = block
                            .get("text")
                            .map(collect_rich_text)
                            .filter(|s| !s.is_empty())
                            .or_else(|| block.get(btype).map(collect_rich_text))
                            .unwrap_or_default();
                        match btype {
                            "heading_1" => body.push_str(&format!("# {text_val} [^{cite_id}]\n\n")),
                            "heading_2" => {
                                body.push_str(&format!("## {text_val} [^{cite_id}]\n\n"))
                            }
                            "heading_3" => {
                                body.push_str(&format!("### {text_val} [^{cite_id}]\n\n"))
                            }
                            "bulleted_list_item" => {
                                body.push_str(&format!("- {text_val} [^{cite_id}]\n"));
                            }
                            "numbered_list_item" => {
                                body.push_str(&format!("1. {text_val} [^{cite_id}]\n"));
                            }
                            "to_do" => {
                                let checked = block
                                    .get("to_do")
                                    .and_then(|v| v.get("checked"))
                                    .and_then(|v| match v {
                                        Parsed::Bool(b) => Some(*b),
                                        _ => None,
                                    })
                                    .unwrap_or(false);
                                let mark = if checked { "x" } else { " " };
                                body.push_str(&format!("- [{mark}] {text_val} [^{cite_id}]\n"));
                            }
                            "quote" | "callout" => {
                                body.push_str(&format!("> {text_val} [^{cite_id}]\n\n"));
                            }
                            "code" => {
                                let lang = block
                                    .get("code")
                                    .and_then(|v| v.get("language"))
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("");
                                body.push_str(&format!(
                                    "```{lang}\n{text_val}\n```\n\nBlock provenance: [^{cite_id}].\n\n"
                                ));
                            }
                            "divider" => body.push_str(&format!("---\n\n[^{cite_id}]\n\n")),
                            "paragraph" => {
                                if !text_val.is_empty() {
                                    body.push_str(&format!("{text_val} [^{cite_id}]\n\n"));
                                }
                            }
                            other => {
                                stats.approximated_blocks += 1;
                                body.push_str(&format!("[{other}] {text_val} [^{cite_id}]\n\n"));
                            }
                        }
                    }
                } else {
                    stats.approximated_blocks += 1;
                }

                body.push('\n');
                for note in footnotes {
                    body.push_str(&note);
                    body.push('\n');
                }

                extensions.push(("x-anchorwatch-source".to_string(), rel.clone()));
                extensions.push(("x-anchorwatch-migrated-at".to_string(), as_of.to_string()));
                extensions.push(("x-notion-page-id".to_string(), page_id.clone()));

                let mut slug = slugify(&title);
                if slug.is_empty() {
                    slug = format!("page-{page_short}");
                }
                let mut relpath = format!("notion/{slug}-{page_short}.md");
                if !used_paths.insert(relpath.clone()) {
                    relpath = format!("notion/{slug}-{page_short}-{idx}.md");
                    used_paths.insert(relpath.clone());
                }

                let content = render_frontmatter_and_body(&ConceptDraft {
                    concept_type: "Notion Page",
                    title: &title,
                    status: &status,
                    owner: owner.as_deref(),
                    generated_at: &generated_at,
                    verified,
                    tags: &tags,
                    sources: &sources,
                    extensions: &extensions,
                    body: &body,
                });
                concepts.push(ConvertedConcept {
                    relpath,
                    concept_type: "Notion Page".to_string(),
                    title,
                    content,
                });
            }
        }

        concepts.sort_by(|a, b| a.relpath.cmp(&b.relpath));
        assets.sort_by(|a, b| a.relpath.cmp(&b.relpath));

        let mut classes = Vec::new();
        let mut drafts = Vec::new();
        push_pair(
            &mut classes,
            &mut drafts,
            stats.pages,
            LedgerDraft {
                construct: "Notion pages and database rows".to_string(),
                count: stats.pages,
                disposition: Disposition::Mapped,
                target: "concept files under notion/".to_string(),
                reason: "each exported page or database row becomes one OKF concept keyed by its title and page id.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.blocks,
            LedgerDraft {
                construct: "Notion blocks".to_string(),
                count: stats.blocks,
                disposition: Disposition::Approximated,
                target: "Markdown sections with block-id sources and footnote citations".to_string(),
                reason: "rich Notion block trees flatten into Markdown while every block id survives in sources and [^b-...] citations.".to_string(),
                load_bearing: false,
                recovery: "re-read the Notion export via the recorded notion:// block provenance".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.mapped_props,
            LedgerDraft {
                construct: "Owner, Last checked, Status, and Tags properties".to_string(),
                count: stats.mapped_props,
                disposition: Disposition::Mapped,
                target: "OKF owner, verified, status, and tags frontmatter fields".to_string(),
                reason: "standard review properties map directly into OKF trust metadata."
                    .to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.extension_props,
            LedgerDraft {
                construct: "additional Notion database properties".to_string(),
                count: stats.extension_props,
                disposition: Disposition::PreservedAsExtension,
                target: "x-notion-* extension keys".to_string(),
                reason:
                    "properties without a standard OKF field survive as producer extension keys."
                        .to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.approximated_blocks,
            LedgerDraft {
                construct: "unsupported Notion block types or unexpanded trees".to_string(),
                count: stats.approximated_blocks,
                disposition: Disposition::Approximated,
                target: "annotated Markdown placeholders with block provenance".to_string(),
                reason: "embeds, synced blocks, or unexpanded pages lack native Markdown equivalents and retain their block citation.".to_string(),
                load_bearing: false,
                recovery: "expand child blocks in the Notion export or inspect the cited block URI".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.excluded_items,
            LedgerDraft {
                construct: "Notion page icons, covers, and comments".to_string(),
                count: stats.excluded_items,
                disposition: Disposition::Excluded,
                target: "not carried".to_string(),
                reason: "visual page chrome and discussion threads sit outside OKF concept bodies."
                    .to_string(),
                load_bearing: false,
                recovery: "consult the original Notion page URL recorded in sources".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            assets.len(),
            LedgerDraft {
                construct: "non-JSON attachment files".to_string(),
                count: assets.len(),
                disposition: Disposition::Mapped,
                target: "the same relative asset paths".to_string(),
                reason: "non-JSON assets carry across byte for byte.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );

        Ok(ProfileOutcome {
            classes,
            concepts,
            drafts,
            assets,
            carried_log: None,
            root_fields: Vec::new(),
        })
    }
}

fn gather_linear_docs<'a>(root: &'a Parsed, out: &mut Vec<&'a Parsed>) {
    if let Some(arr) = root.as_arr() {
        for item in arr {
            gather_linear_docs(item, out);
        }
        return;
    }
    let Some(obj) = root.as_obj() else {
        return;
    };
    if obj.contains_key("title") && (obj.contains_key("content") || obj.contains_key("id")) {
        out.push(root);
        return;
    }
    if let Some(data) = obj.get("data") {
        gather_linear_docs(data, out);
    }
    for key in ["documents", "nodes"] {
        if let Some(val) = obj.get(key) {
            gather_linear_docs(val, out);
        }
    }
}

#[derive(Default)]
struct LinearStats {
    docs: usize,
    mapped_props: usize,
    extension_props: usize,
    approximated_content: usize,
    excluded_items: usize,
}

impl Profile for LinearDocsProfile {
    fn name(&self) -> &str {
        "linear-docs"
    }

    fn convert_tree(&self, source: &Path, as_of: &str) -> Result<ProfileOutcome, String> {
        let mut files = Vec::new();
        collect_files(source, source, &mut files);
        files.sort();

        let mut concepts = Vec::new();
        let mut assets = Vec::new();
        let mut stats = LinearStats::default();
        let mut used_paths: BTreeSet<String> = BTreeSet::new();

        for rel in &files {
            if rel.split('/').any(|s| s.starts_with('.')) {
                continue;
            }
            let path = source.join(rel);
            if !rel.ends_with(".json") {
                let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
                assets.push(AssetFile {
                    relpath: rel.clone(),
                    bytes,
                });
                continue;
            }
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
            let parsed = parse(&text).ok_or_else(|| format!("invalid Linear JSON in {rel}"))?;
            let mut docs = Vec::new();
            gather_linear_docs(&parsed, &mut docs);

            for (idx, doc) in docs.into_iter().enumerate() {
                stats.docs += 1;
                let doc_id = doc
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("{rel}-{idx}"));
                let d_short = short_id(&doc_id);
                let title = doc
                    .get("title")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("Linear document {d_short}"));
                let url = doc
                    .get("url")
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("linear://document/{doc_id}"));

                let owner = doc
                    .get("owner")
                    .or_else(|| doc.get("creator"))
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.get("name").and_then(|n| n.as_str()).map(str::to_string))
                            .or_else(|| v.get("email").and_then(|n| n.as_str()).map(str::to_string))
                    });
                if owner.is_some() {
                    stats.mapped_props += 1;
                }

                let last_checked = doc
                    .get("lastChecked")
                    .or_else(|| doc.get("last_checked"))
                    .or_else(|| doc.get("verifiedAt"))
                    .and_then(|v| v.as_str())
                    .and_then(normalize_timestamp);
                if last_checked.is_some() {
                    stats.mapped_props += 1;
                }

                let status = doc
                    .get("status")
                    .or_else(|| doc.get("state"))
                    .and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.get("name").and_then(|n| n.as_str()).map(str::to_string))
                    })
                    .map(|raw| {
                        stats.mapped_props += 1;
                        normalize_okf_status(&raw).to_string()
                    })
                    .unwrap_or_else(|| "stable".to_string());

                let generated_at = doc
                    .get("updatedAt")
                    .or_else(|| doc.get("createdAt"))
                    .and_then(|v| v.as_str())
                    .and_then(normalize_timestamp)
                    .unwrap_or_else(|| as_of.to_string());

                let mut tags = Vec::new();
                if let Some(labels) = doc.get("labels").and_then(|v| v.as_arr()) {
                    for label in labels {
                        if let Some(name) = label
                            .as_str()
                            .or_else(|| label.get("name").and_then(|n| n.as_str()))
                        {
                            tags.push(name.to_string());
                        }
                    }
                    if !tags.is_empty() {
                        stats.mapped_props += 1;
                    }
                }

                let mut extensions = vec![
                    ("x-anchorwatch-source".to_string(), rel.clone()),
                    ("x-anchorwatch-migrated-at".to_string(), as_of.to_string()),
                    ("x-linear-document-id".to_string(), doc_id.clone()),
                ];
                stats.extension_props += 1;
                for (json_key, xkey) in [
                    ("slugId", "x-linear-slug"),
                    ("team", "x-linear-team"),
                    ("project", "x-linear-project"),
                ] {
                    if let Some(val) = doc.get(json_key).and_then(|v| {
                        v.as_str()
                            .map(str::to_string)
                            .or_else(|| v.get("name").and_then(|n| n.as_str()).map(str::to_string))
                    }) {
                        extensions.push((xkey.to_string(), val));
                        stats.extension_props += 1;
                    }
                }

                if let Some(comments) = doc.get("comments").and_then(|v| v.as_arr()) {
                    stats.excluded_items += comments.len();
                }
                if let Some(attachments) = doc.get("attachments").and_then(|v| v.as_arr()) {
                    stats.excluded_items += attachments.len();
                }
                if let Some(reactions) = doc.get("reactions").and_then(|v| v.as_arr()) {
                    stats.excluded_items += reactions.len();
                }

                let raw_content = doc.get("content").and_then(|v| v.as_str()).unwrap_or("");
                stats.approximated_content += 1;
                let cite_id = format!("doc-{d_short}");
                let sources = vec![(cite_id.clone(), url.clone(), None)];
                let body = format!(
                    "{}\n\nSource provenance: [^{cite_id}].\n\n[^{cite_id}]: Linear document {doc_id} ({url})\n",
                    raw_content.trim_end()
                );

                let actor = normalize_actor(owner.as_deref());
                let verified = last_checked.as_deref().map(|ts| (actor.as_str(), ts));

                let mut slug = slugify(&title);
                if slug.is_empty() {
                    slug = format!("doc-{d_short}");
                }
                let mut relpath = format!("linear/{slug}-{d_short}.md");
                if !used_paths.insert(relpath.clone()) {
                    relpath = format!("linear/{slug}-{d_short}-{idx}.md");
                    used_paths.insert(relpath.clone());
                }

                let content = render_frontmatter_and_body(&ConceptDraft {
                    concept_type: "Linear Document",
                    title: &title,
                    status: &status,
                    owner: owner.as_deref(),
                    generated_at: &generated_at,
                    verified,
                    tags: &tags,
                    sources: &sources,
                    extensions: &extensions,
                    body: &body,
                });
                concepts.push(ConvertedConcept {
                    relpath,
                    concept_type: "Linear Document".to_string(),
                    title,
                    content,
                });
            }
        }

        concepts.sort_by(|a, b| a.relpath.cmp(&b.relpath));
        assets.sort_by(|a, b| a.relpath.cmp(&b.relpath));

        let mut classes = Vec::new();
        let mut drafts = Vec::new();
        push_pair(
            &mut classes,
            &mut drafts,
            stats.docs,
            LedgerDraft {
                construct: "Linear documents".to_string(),
                count: stats.docs,
                disposition: Disposition::Mapped,
                target: "concept files under linear/".to_string(),
                reason: "each exported Linear document converts to an OKF concept carrying its document provenance.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.mapped_props,
            LedgerDraft {
                construct: "Owner, Last checked, Status, and Labels".to_string(),
                count: stats.mapped_props,
                disposition: Disposition::Mapped,
                target: "OKF owner, verified, status, and tags frontmatter fields".to_string(),
                reason:
                    "document ownership, review timestamps, status, and labels map to OKF fields."
                        .to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.extension_props,
            LedgerDraft {
                construct: "Linear document ids, slugs, teams, and projects".to_string(),
                count: stats.extension_props,
                disposition: Disposition::PreservedAsExtension,
                target: "x-linear-* extension keys".to_string(),
                reason: "workspace hierarchy metadata survives as extension keys.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.approximated_content,
            LedgerDraft {
                construct: "Linear ProseMirror/Markdown extensions".to_string(),
                count: stats.approximated_content,
                disposition: Disposition::Approximated,
                target: "standard Markdown body with [^doc-...] source citation".to_string(),
                reason: "Linear-specific issue embeds and mention tokens stay literal Markdown text without live Linear UI cards.".to_string(),
                load_bearing: false,
                recovery: "follow the Linear document URI recorded in sources".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.excluded_items,
            LedgerDraft {
                construct: "Linear comments, attachments, and reactions".to_string(),
                count: stats.excluded_items,
                disposition: Disposition::Excluded,
                target: "not carried".to_string(),
                reason: "comment threads, reactions, and unbundled attachments are excluded from concept bodies.".to_string(),
                load_bearing: false,
                recovery: "inspect the original Linear document URL recorded in sources".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            assets.len(),
            LedgerDraft {
                construct: "non-JSON asset files".to_string(),
                count: assets.len(),
                disposition: Disposition::Mapped,
                target: "the same relative asset paths".to_string(),
                reason: "non-JSON assets copy across unchanged.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );

        Ok(ProfileOutcome {
            classes,
            concepts,
            drafts,
            assets,
            carried_log: None,
            root_fields: Vec::new(),
        })
    }
}

#[derive(Default)]
struct RepoDocsStats {
    docs: usize,
    mapped_props: usize,
    extension_props: usize,
    approximated_markup: usize,
    excluded_indexes: usize,
}

impl Profile for RepoDocsProfile {
    fn name(&self) -> &str {
        "repo-docs"
    }

    fn convert_tree(&self, source: &Path, as_of: &str) -> Result<ProfileOutcome, String> {
        let mut files = Vec::new();
        collect_files(source, source, &mut files);
        files.sort();

        let mut concepts = Vec::new();
        let mut assets = Vec::new();
        let mut stats = RepoDocsStats::default();

        for rel in &files {
            if rel
                .split('/')
                .any(|s| s.starts_with('.') || s == "node_modules" || s == "target")
            {
                continue;
            }
            let path = source.join(rel);
            let base = rel.rsplit('/').next().unwrap_or(rel);
            if base == "index.md" || rel == "log.md" || rel == "LOSS-LEDGER.md" {
                stats.excluded_indexes += 1;
                continue;
            }
            if !rel.ends_with(".md") {
                let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
                assets.push(AssetFile {
                    relpath: rel.clone(),
                    bytes,
                });
                continue;
            }

            let raw_bytes = std::fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
            let src_hash = sha256_hex(&raw_bytes);
            let text = String::from_utf8(raw_bytes)
                .map_err(|_| format!("non-UTF-8 Markdown file: {rel}"))?;
            stats.docs += 1;

            let (spans, body_raw) = split_spans(&text);
            let stem = base.trim_end_matches(".md");
            let mut title = body_raw
                .lines()
                .find_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
                .unwrap_or_else(|| stem.to_string());
            let mut concept_type = "Document".to_string();
            let mut owner: Option<String> = None;
            let mut last_checked: Option<String> = None;
            let mut status = "stable".to_string();
            let mut tags: Vec<String> = Vec::new();
            let mut extensions: Vec<(String, String)> = vec![
                ("x-anchorwatch-source".to_string(), rel.clone()),
                ("x-anchorwatch-migrated-at".to_string(), as_of.to_string()),
                ("x-anchorwatch-source-sha256".to_string(), src_hash.clone()),
            ];
            stats.extension_props += 1;

            for span in &spans {
                let raw_val = span
                    .lines
                    .first()
                    .and_then(|l| l.split_once(':'))
                    .map(|(_, v)| v.trim().trim_matches('"').trim_matches('\'').to_string())
                    .unwrap_or_default();
                if raw_val.is_empty() && span.key != "tags" {
                    continue;
                }
                match span.key.as_str() {
                    "type" => {
                        concept_type = raw_val;
                        stats.mapped_props += 1;
                    }
                    "title" => {
                        title = raw_val;
                        stats.mapped_props += 1;
                    }
                    "owner" | "author" | "maintainer" => {
                        owner = Some(raw_val);
                        stats.mapped_props += 1;
                    }
                    "last_checked" | "last_reviewed" | "verified_at" => {
                        if let Some(ts) = normalize_timestamp(&raw_val) {
                            last_checked = Some(ts);
                            stats.mapped_props += 1;
                        }
                    }
                    "status" => {
                        status = normalize_okf_status(&raw_val).to_string();
                        stats.mapped_props += 1;
                    }
                    "tags" => {
                        let inner = raw_val.trim_start_matches('[').trim_end_matches(']');
                        tags = inner
                            .split(',')
                            .map(|t| t.trim().trim_matches('"').trim_matches('\''))
                            .filter(|t| !t.is_empty())
                            .map(str::to_string)
                            .collect();
                        if !tags.is_empty() {
                            stats.mapped_props += 1;
                        }
                    }
                    other => {
                        let slug = slugify(other);
                        if !slug.is_empty() && !raw_val.is_empty() {
                            extensions.push((format!("x-repo-{slug}"), raw_val));
                            stats.extension_props += 1;
                        }
                    }
                }
            }

            if body_raw.contains("<!--")
                || body_raw.contains("<details")
                || body_raw.contains("<img")
            {
                stats.approximated_markup += 1;
            }
            // Flattening relative repo-doc links (such as ../CONTRIBUTING.md)
            // without rewriting repo-external paths is always approximated.
            if body_raw.contains("](") {
                stats.approximated_markup += 1;
            }

            let actor = normalize_actor(owner.as_deref());
            let verified = last_checked.as_deref().map(|ts| (actor.as_str(), ts));
            let generated_at = modified_at(&path);
            let sources = vec![(
                "src".to_string(),
                format!("repo://{rel}"),
                Some(src_hash.clone()),
            )];
            let body = format!(
                "{}\n\nSource provenance: [^src].\n\n[^src]: Source file `{rel}` (sha256 `{src_hash}`)\n",
                body_raw.trim_end()
            );

            let content = render_frontmatter_and_body(&ConceptDraft {
                concept_type: &concept_type,
                title: &title,
                status: &status,
                owner: owner.as_deref(),
                generated_at: &generated_at,
                verified,
                tags: &tags,
                sources: &sources,
                extensions: &extensions,
                body: &body,
            });
            concepts.push(ConvertedConcept {
                relpath: rel.clone(),
                concept_type,
                title,
                content,
            });
        }

        concepts.sort_by(|a, b| a.relpath.cmp(&b.relpath));
        assets.sort_by(|a, b| a.relpath.cmp(&b.relpath));

        let mut classes = Vec::new();
        let mut drafts = Vec::new();
        push_pair(
            &mut classes,
            &mut drafts,
            stats.docs,
            LedgerDraft {
                construct: "repository Markdown documents".to_string(),
                count: stats.docs,
                disposition: Disposition::Mapped,
                target: "OKF concepts at matching relative paths with SHA-256 provenance".to_string(),
                reason: "each Markdown file becomes an OKF concept citing its source path and SHA-256 digest.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.mapped_props,
            LedgerDraft {
                construct: "source frontmatter fields (Owner, Last checked, Status, Title)"
                    .to_string(),
                count: stats.mapped_props,
                disposition: Disposition::Mapped,
                target: "OKF owner, verified, status, and title fields".to_string(),
                reason: "existing review and title fields map into OKF frontmatter.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.extension_props,
            LedgerDraft {
                construct: "custom repository frontmatter keys".to_string(),
                count: stats.extension_props,
                disposition: Disposition::PreservedAsExtension,
                target: "x-repo-* extension keys".to_string(),
                reason: "non-standard repository metadata carries across under x-repo-*."
                    .to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.approximated_markup,
            LedgerDraft {
                construct: "inline HTML comments, tags, or relative repo links".to_string(),
                count: stats.approximated_markup,
                disposition: Disposition::Approximated,
                target: "literal Markdown body".to_string(),
                reason: "raw HTML fragments and repo-relative links stay literal without rewriting external repository targets.".to_string(),
                load_bearing: false,
                recovery: "review relative links inside the converted OKF bundle".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            stats.excluded_indexes,
            LedgerDraft {
                construct: "existing index.md or log.md files".to_string(),
                count: stats.excluded_indexes,
                disposition: Disposition::Excluded,
                target: "regenerated OKF index.md and log.md".to_string(),
                reason: "directory indexes and logs are regenerated by the migrator for the converted concept set.".to_string(),
                load_bearing: false,
                recovery: "carry prose from old index files into a concept page if needed".to_string(),
            },
        );
        push_pair(
            &mut classes,
            &mut drafts,
            assets.len(),
            LedgerDraft {
                construct: "non-Markdown repository assets".to_string(),
                count: assets.len(),
                disposition: Disposition::Mapped,
                target: "matching asset paths".to_string(),
                reason: "non-Markdown assets copy across byte for byte.".to_string(),
                load_bearing: false,
                recovery: "none needed".to_string(),
            },
        );

        Ok(ProfileOutcome {
            classes,
            concepts,
            drafts,
            assets,
            carried_log: None,
            root_fields: Vec::new(),
        })
    }
}
