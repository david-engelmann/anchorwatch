//! Definition-versus-live-schema drift upkeep for semantic layers.
//!
//! No vendor semantic layer stores a trusted stamp comparing a
//! definition against the live warehouse schema, so drift, a column
//! renamed or dropped under a metric or view that still references
//! it, is always computed by whoever checks. That computation is
//! the trust auditor's, under the same split as the bundle engine.
//! The auditor computes findings; this module is the upkeep half.
//! It owns the cadence, loading exported definition and schema
//! snapshots, keying each check on their hashes, queueing findings
//! in the shared queue vocabulary, carrying items across checks
//! with their first-raised run intact, and closing an item only
//! when a later check no longer reports it.
//!
//! Both inputs arrive as exported files. The engine never connects
//! to a warehouse and never holds a vendor credential. Definition
//! shapes are read in the grading programme's gradeability order
//! and routed on the document's own keys, never on its file name.
//! First, the dbt semantic manifest, plain JSON in git, and the
//! Apache Ossie semantic model in either of its JSON and YAML
//! forms, whose fields declare logical types, making type drift
//! checkable in that shape too. Second, the Snowflake semantic
//! view YAML, which also declares a type per element, making type
//! drift checkable where the dbt shape declares none. Third, the
//! Databricks shapes, the metric view
//! YAML and the Genie space's serialized JSON, whose declared
//! column configurations are the space's checkable surface.
//! Fourth, the Neo4j Ontology Graph Specification document in
//! either of its forms, whose properties declare Neo4j types and
//! whose source mappings bind those properties to physical
//! columns by name. The live side is a JSON column listing in
//! the shape this module documents, whatever tool exported it.
//!
//! Until the real auditor publishes its drift interface, checks run
//! against [`StubDriftAuditor`], which implements the comparison in
//! mechanical form. The stub is a test instrument for the cadence
//! and queue contract, never a second auditor, and it is removed
//! when the real interface lands. Its rule identifiers are in the
//! AW-DRF series and are expected to be replaced by the auditor's
//! own when the records reconcile.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::auditor::Severity;
use crate::json::{Json, Parsed, parse};
use crate::queue::{
    DEFINITION_DRIFT, QUEUE_SCHEMA_VERSION, QueueItem, QueueState, queue_item_json,
    render_queue_json, sort_queue, write_durably,
};
use crate::sha256::sha256_hex;
use crate::time::parse_timestamp;
use crate::upkeep::{Mode, merge_queue};

/// The drift auditor's report schema version this build emits.
pub const DRIFT_SCHEMA_VERSION: &str = "1";

/// One column reference extracted from a definition snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColumnRef {
    /// The artifact carrying the reference, model, kind, and name.
    pub artifact: String,
    /// The semantic model the element belongs to.
    pub model: String,
    /// The element kind, entity, dimension, or measure.
    pub kind: String,
    /// The warehouse relation the model reads.
    pub relation: String,
    /// The referenced column name.
    pub column: String,
    /// The type the definition declares for the column, when the
    /// definition shape carries one. The dbt manifest does not;
    /// the Snowflake semantic view does.
    pub declared_type: Option<String>,
}

/// A parsed definition snapshot.
#[derive(Debug, Clone)]
pub struct Definitions {
    /// The input format this snapshot was read from.
    pub format: String,
    /// The source label recorded in evidence.
    pub source: String,
    /// The snapshot hash of the source bytes.
    pub hash: String,
    /// Semantic models seen in the snapshot.
    pub models: usize,
    /// Column references, in artifact order.
    pub references: Vec<ColumnRef>,
}

/// A parsed live-schema snapshot.
#[derive(Debug, Clone)]
pub struct LiveSchema {
    /// The source label recorded in evidence.
    pub source: String,
    /// The snapshot hash of the source bytes.
    pub hash: String,
    /// Relation name to its columns, column name to declared type.
    pub tables: BTreeMap<String, BTreeMap<String, String>>,
}

/// One drift finding from the auditor, keyed by its rule identifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftFinding {
    /// The stable rule identifier, part of the auditor contract.
    pub rule_id: String,
    /// The finding severity.
    pub severity: Severity,
    /// The definition artifact the finding is about.
    pub artifact: String,
    /// The evidence values behind the finding.
    pub evidence: Vec<(String, String)>,
}

/// The drift auditor contract. Implementations compute findings
/// from two snapshots and never mutate anything.
pub trait DriftAuditor {
    /// The auditor's name, recorded in every check report.
    fn name(&self) -> &str;
    /// Compares the definition snapshot against the live schema.
    fn audit(&self, definitions: &Definitions, live: &LiveSchema) -> Vec<DriftFinding>;
}

/// The sanctioned stub drift auditor. Implements the comparison in
/// mechanical form. See the module documentation before relying on
/// it for anything beyond the cadence contract's own tests.
pub struct StubDriftAuditor;

impl DriftAuditor for StubDriftAuditor {
    fn name(&self) -> &str {
        "stub"
    }

    fn audit(&self, definitions: &Definitions, live: &LiveSchema) -> Vec<DriftFinding> {
        let mut findings = Vec::new();
        let referenced: BTreeMap<&str, BTreeSet<&str>> = {
            let mut map: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
            for reference in &definitions.references {
                map.entry(reference.relation.as_str())
                    .or_default()
                    .insert(reference.column.as_str());
            }
            map
        };
        for reference in &definitions.references {
            let base_evidence = vec![
                ("file".to_string(), definitions.source.clone()),
                ("relation".to_string(), reference.relation.clone()),
                ("column".to_string(), reference.column.clone()),
            ];
            let Some(table) = live.tables.get(&reference.relation) else {
                let mut evidence = base_evidence.clone();
                evidence.push((
                    "observation".to_string(),
                    "relation absent from live schema".to_string(),
                ));
                findings.push(DriftFinding {
                    rule_id: "AW-DRF-01".to_string(),
                    severity: Severity::Error,
                    artifact: reference.artifact.clone(),
                    evidence,
                });
                continue;
            };
            if let Some(live_type) = table.get(&reference.column) {
                if let Some(declared) = &reference.declared_type
                    && !live_type.is_empty()
                    && type_family(declared) != type_family(live_type)
                {
                    let mut evidence = base_evidence;
                    evidence.push(("declared_type".to_string(), declared.clone()));
                    evidence.push(("live_type".to_string(), live_type.clone()));
                    evidence.push((
                        "observation".to_string(),
                        "declared type family differs from live type family".to_string(),
                    ));
                    findings.push(DriftFinding {
                        rule_id: "AW-DRF-03".to_string(),
                        severity: Severity::Error,
                        artifact: reference.artifact.clone(),
                        evidence,
                    });
                }
                continue;
            }
            let wanted = normalize(&reference.column);
            let candidates: Vec<&String> = table
                .keys()
                .filter(|name| {
                    normalize(name) == wanted
                        && !referenced
                            .get(reference.relation.as_str())
                            .is_some_and(|cols| cols.contains(name.as_str()))
                })
                .collect();
            if candidates.len() == 1 {
                let mut evidence = base_evidence;
                evidence.push((
                    "observation".to_string(),
                    "referenced column absent; one rename candidate in live schema".to_string(),
                ));
                evidence.push(("candidate".to_string(), candidates[0].clone()));
                findings.push(DriftFinding {
                    rule_id: "AW-DRF-02".to_string(),
                    severity: Severity::Warning,
                    artifact: reference.artifact.clone(),
                    evidence,
                });
            } else {
                let mut evidence = base_evidence;
                evidence.push((
                    "observation".to_string(),
                    "referenced column absent from live schema".to_string(),
                ));
                findings.push(DriftFinding {
                    rule_id: "AW-DRF-01".to_string(),
                    severity: Severity::Error,
                    artifact: reference.artifact.clone(),
                    evidence,
                });
            }
        }
        findings.sort_by(|a, b| {
            a.rule_id
                .cmp(&b.rule_id)
                .then_with(|| a.artifact.cmp(&b.artifact))
        });
        findings
    }
}

/// The type family a declared or live type belongs to, for the
/// type-drift comparison. Vendor spellings differ, so known
/// spellings fold into families; an unlisted spelling is its own
/// family and matches only itself. The real auditor's type model
/// replaces this table when its interface lands.
fn type_family(declared: &str) -> String {
    let base = declared
        .split('(')
        .next()
        .unwrap_or(declared)
        .trim()
        .to_lowercase();
    match base.as_str() {
        "text" | "varchar" | "char" | "character" | "character varying" | "string" | "nvarchar"
        | "nchar" => "text".to_string(),
        "number" | "numeric" | "decimal" | "dec" | "int" | "integer" | "bigint" | "smallint"
        | "tinyint" | "int2" | "int4" | "int8" | "float" | "float4" | "float8" | "double"
        | "double precision" | "real" => "number".to_string(),
        "boolean" | "bool" => "boolean".to_string(),
        "date" => "date".to_string(),
        "timestamp"
        | "timestamp_ntz"
        | "timestamp_ltz"
        | "timestamp_tz"
        | "timestamptz"
        | "datetimetz"
        | "timestamp with time zone"
        | "timestamp without time zone"
        | "datetime" => "timestamp".to_string(),
        "time" => "time".to_string(),
        "binary" | "varbinary" | "blob" => "binary".to_string(),
        other => other.to_string(),
    }
}

/// The name comparison the rename-candidate rule uses, case folded
/// with underscores and hyphens removed.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| *c != '_' && *c != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

/// Whether a definition expression is a plain column identifier.
/// Expressions that compute are not column references the stub can
/// check, and it skips them rather than guessing.
fn is_plain_identifier(expr: &str) -> bool {
    let mut chars = expr.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Relation names compare after quote removal, because exporters
/// disagree about quoting dotted names.
fn normalize_relation(name: &str) -> String {
    name.chars().filter(|c| *c != '"' && *c != '`').collect()
}

/// Loads a dbt semantic manifest as a definition snapshot. The
/// manifest's semantic models carry entities, dimensions, and
/// measures whose expressions name warehouse columns. An element
/// with no expression references the column of its own name.
pub fn load_dbt_manifest(text: &str, source: &str, hash: String) -> Result<Definitions, String> {
    let root = parse(text).ok_or_else(|| format!("definitions do not parse as JSON: {source}"))?;
    dbt_from_parsed(&root, source, hash)
}

fn dbt_from_parsed(root: &Parsed, source: &str, hash: String) -> Result<Definitions, String> {
    let models = root
        .get("semantic_models")
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("no semantic_models array in {source}"))?;
    let mut references = Vec::new();
    for model in models {
        let Some(model_name) = model.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let relation = model
            .get("node_relation")
            .and_then(|v| v.get("relation_name"))
            .and_then(|v| v.as_str())
            .map(normalize_relation)
            .unwrap_or_default();
        for (key, kind) in [
            ("entities", "entity"),
            ("dimensions", "dimension"),
            ("measures", "measure"),
        ] {
            let Some(elements) = model.get(key).and_then(|v| v.as_arr()) else {
                continue;
            };
            for element in elements {
                let Some(name) = element.get("name").and_then(|v| v.as_str()) else {
                    continue;
                };
                let column = element.get("expr").and_then(|v| v.as_str()).unwrap_or(name);
                if !is_plain_identifier(column) {
                    continue;
                }
                references.push(ColumnRef {
                    artifact: format!("{model_name}.{kind}.{name}"),
                    model: model_name.to_string(),
                    kind: kind.to_string(),
                    relation: relation.clone(),
                    column: column.to_string(),
                    declared_type: None,
                });
            }
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "dbt-semantic-manifest".to_string(),
        source: source.to_string(),
        hash,
        models: models.len(),
        references,
    })
}

/// Loads a live-schema snapshot. The shape is a JSON object with a
/// `tables` object mapping each relation name to an object with a
/// `columns` array, each column an object with `name` and an
/// optional `type`. Any exporter that can list a warehouse's
/// columns can produce it.
pub fn load_live_schema(text: &str, source: &str, hash: String) -> Result<LiveSchema, String> {
    let root =
        parse(text).ok_or_else(|| format!("live schema does not parse as JSON: {source}"))?;
    let tables = root
        .get("tables")
        .and_then(|v| v.as_obj())
        .ok_or_else(|| format!("no tables object in {source}"))?;
    let mut out: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for (relation, table) in tables {
        let mut columns = BTreeMap::new();
        if let Some(cols) = table.get("columns").and_then(|v| v.as_arr()) {
            for col in cols {
                if let Some(name) = col.get("name").and_then(|v| v.as_str()) {
                    let declared = col
                        .get("type")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    columns.insert(name.to_string(), declared);
                }
            }
        }
        out.insert(normalize_relation(relation), columns);
    }
    Ok(LiveSchema {
        source: source.to_string(),
        hash,
        tables: out,
    })
}

/// A node in the narrow YAML reader. The block shapes a
/// machine-exported semantic view uses are represented, mappings,
/// lists, and scalar values, together with single-line flow maps
/// whose values are scalars. Flow sequences and block scalars
/// are not read as the collections they spell; a document whose
/// read keys depend on them is outside the covered shapes.
enum Yaml {
    Scalar(String),
    List(Vec<Yaml>),
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    fn get(&self, key: &str) -> Option<&Yaml> {
        match self {
            Yaml::Map(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    fn as_scalar(&self) -> Option<&str> {
        match self {
            Yaml::Scalar(value) => Some(value),
            _ => None,
        }
    }

    fn as_list(&self) -> Option<&[Yaml]> {
        match self {
            Yaml::List(items) => Some(items),
            _ => None,
        }
    }
}

#[derive(Clone)]
struct YamlLine {
    indent: usize,
    text: String,
}

/// Splits YAML text into content lines with comments removed and
/// indentation measured. A tab in the indentation makes the file
/// unreadable to this reader, and the empty result says so.
fn yaml_lines(text: &str) -> Vec<YamlLine> {
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = strip_yaml_comment(raw);
        if line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        if line[indent..].starts_with('\t') {
            return Vec::new();
        }
        out.push(YamlLine {
            indent,
            text: line[indent..].trim_end().to_string(),
        });
    }
    out
}

fn strip_yaml_comment(line: &str) -> String {
    let mut in_single = false;
    let mut in_double = false;
    let mut prev = ' ';
    for (i, ch) in line.char_indices() {
        match ch {
            '\'' if !in_double => in_single = !in_single,
            '"' if !in_single => in_double = !in_double,
            '#' if !in_single && !in_double && prev.is_whitespace() => {
                return line[..i].trim_end().to_string();
            }
            _ => {}
        }
        prev = ch;
    }
    line.to_string()
}

fn yaml_is_map_line(text: &str) -> bool {
    match text.find(':') {
        Some(idx) => idx + 1 == text.len() || text[idx + 1..].starts_with(' '),
        None => false,
    }
}

fn yaml_split_key(text: &str) -> Option<(String, String)> {
    let idx = text.find(':')?;
    if idx + 1 < text.len() && !text[idx + 1..].starts_with(' ') {
        return None;
    }
    let key = unquote_yaml(text[..idx].trim());
    let value = if idx + 1 < text.len() {
        text[idx + 1..].trim().to_string()
    } else {
        String::new()
    };
    Some((key, value))
}

/// Parses a single-line flow map with scalar values, the shape
/// a one-key object like an OSI field's expression takes in
/// hand-authored YAML. Returns None when the value is not a flat
/// flow map of that kind, so the document fails to parse rather
/// than being read approximately.
fn yaml_flow_map(value: &str) -> Option<Yaml> {
    let inner = value.strip_prefix('{')?.strip_suffix('}')?.trim();
    if inner.is_empty() {
        return Some(Yaml::Map(Vec::new()));
    }
    let mut pairs = Vec::new();
    for part in inner.split(',') {
        let (key, raw) = yaml_split_key(part.trim())?;
        if raw.is_empty() || raw.starts_with('{') || raw.starts_with('[') {
            return None;
        }
        pairs.push((key, Yaml::Scalar(unquote_yaml(&raw))));
    }
    Some(Yaml::Map(pairs))
}

fn unquote_yaml(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed[1..trimmed.len() - 1]
            .replace("\\\"", "\"")
            .replace("\\\\", "\\")
    } else if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        trimmed[1..trimmed.len() - 1].replace("''", "'")
    } else {
        trimmed.to_string()
    }
}

/// Parses the block starting at `start`, whose lines sit at
/// `indent`. Returns the node and the first unconsumed line index.
/// Nesting beyond the depth cap is refused whole, as the JSON
/// reader refuses its own deeper nesting.
fn yaml_block(
    lines: &[YamlLine],
    start: usize,
    indent: usize,
    depth: usize,
) -> Option<(Yaml, usize)> {
    if depth > 128 {
        return None;
    }
    let first = lines.get(start)?;
    if first.indent != indent {
        return None;
    }
    if first.text == "-" || first.text.starts_with("- ") {
        let mut items = Vec::new();
        let mut i = start;
        while i < lines.len()
            && lines[i].indent == indent
            && (lines[i].text == "-" || lines[i].text.starts_with("- "))
        {
            let rest = lines[i].text[1..].trim_start().to_string();
            if rest.is_empty() {
                let next_indent = lines.get(i + 1).map(|l| l.indent)?;
                if next_indent <= indent {
                    return None;
                }
                let (value, next) = yaml_block(lines, i + 1, next_indent, depth + 1)?;
                items.push(value);
                i = next;
            } else {
                let mut sub = vec![YamlLine {
                    indent: indent + 2,
                    text: rest,
                }];
                let mut j = i + 1;
                while j < lines.len() && lines[j].indent > indent {
                    sub.push(lines[j].clone());
                    j += 1;
                }
                let (value, used) = yaml_block(&sub, 0, indent + 2, depth + 1)?;
                if used != sub.len() {
                    return None;
                }
                items.push(value);
                i = j;
            }
        }
        return Some((Yaml::List(items), i));
    }
    if yaml_is_map_line(&first.text) {
        let mut pairs = Vec::new();
        let mut i = start;
        while i < lines.len() && lines[i].indent == indent && yaml_is_map_line(&lines[i].text) {
            let (key, raw_value) = yaml_split_key(&lines[i].text)?;
            if raw_value.is_empty() {
                match lines.get(i + 1) {
                    Some(next)
                        if next.indent == indent
                            && (next.text == "-" || next.text.starts_with("- ")) =>
                    {
                        let (value, after) = yaml_block(lines, i + 1, indent, depth + 1)?;
                        pairs.push((key, value));
                        i = after;
                    }
                    Some(next) if next.indent > indent => {
                        let (value, after) = yaml_block(lines, i + 1, next.indent, depth + 1)?;
                        pairs.push((key, value));
                        i = after;
                    }
                    _ => {
                        pairs.push((key, Yaml::Scalar(String::new())));
                        i += 1;
                    }
                }
            } else if raw_value.starts_with('{') {
                let value = yaml_flow_map(&raw_value)?;
                pairs.push((key, value));
                i += 1;
            } else {
                pairs.push((key, Yaml::Scalar(unquote_yaml(&raw_value))));
                i += 1;
            }
        }
        return Some((Yaml::Map(pairs), i));
    }
    Some((Yaml::Scalar(unquote_yaml(&first.text)), start + 1))
}

/// Parses YAML text with the narrow reader. Returns None when the
/// text uses shapes the reader does not cover.
fn parse_yaml(text: &str) -> Option<Yaml> {
    let lines = yaml_lines(text);
    if lines.is_empty() {
        return None;
    }
    let (value, next) = yaml_block(&lines, 0, lines[0].indent, 0)?;
    if next != lines.len() {
        return None;
    }
    Some(value)
}

/// The column an element expression references, the segment after
/// the last dot when it is a plain identifier. A computed
/// expression is not a reference this reader checks.
fn expr_column(expr: &str) -> Option<String> {
    let last = expr.rsplit('.').next()?.trim();
    if is_plain_identifier(last) {
        Some(last.to_string())
    } else {
        None
    }
}

/// Loads a Snowflake semantic view YAML export as a definition
/// snapshot, the shape the platform's own read function for
/// semantic views produces. Each table's facts, dimensions, and
/// time dimensions reference columns of the table's base relation
/// and declare a type. Metrics compose facts rather than naming
/// columns, so they are not references.
pub fn load_snowflake_view(text: &str, source: &str, hash: String) -> Result<Definitions, String> {
    let root = parse_yaml(text)
        .ok_or_else(|| format!("definitions do not parse as semantic view YAML: {source}"))?;
    snowflake_from_yaml(&root, source, hash)
}

fn snowflake_from_yaml(root: &Yaml, source: &str, hash: String) -> Result<Definitions, String> {
    let tables = root
        .get("tables")
        .and_then(|v| v.as_list())
        .ok_or_else(|| format!("no tables list in {source}"))?;
    let mut references = Vec::new();
    for table in tables {
        let Some(table_name) = table.get("name").and_then(|v| v.as_scalar()) else {
            continue;
        };
        let relation = match table.get("base_table") {
            Some(base) => {
                let parts: Vec<&str> = ["database", "schema", "table"]
                    .iter()
                    .filter_map(|key| base.get(key).and_then(|v| v.as_scalar()))
                    .filter(|part| !part.is_empty())
                    .collect();
                if parts.is_empty() {
                    table_name.to_string()
                } else {
                    normalize_relation(&parts.join("."))
                }
            }
            None => table_name.to_string(),
        };
        for (key, kind) in [
            ("facts", "fact"),
            ("dimensions", "dimension"),
            ("time_dimensions", "time_dimension"),
        ] {
            let Some(elements) = table.get(key).and_then(|v| v.as_list()) else {
                continue;
            };
            for element in elements {
                let Some(name) = element.get("name").and_then(|v| v.as_scalar()) else {
                    continue;
                };
                let Some(expr) = element.get("expr").and_then(|v| v.as_scalar()) else {
                    continue;
                };
                let Some(column) = expr_column(expr) else {
                    continue;
                };
                let declared_type = element
                    .get("data_type")
                    .and_then(|v| v.as_scalar())
                    .map(|t| t.to_lowercase());
                references.push(ColumnRef {
                    artifact: format!("{table_name}.{kind}.{name}"),
                    model: table_name.to_string(),
                    kind: kind.to_string(),
                    relation: relation.clone(),
                    column,
                    declared_type,
                });
            }
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "snowflake-semantic-view".to_string(),
        source: source.to_string(),
        hash,
        models: tables.len(),
        references,
    })
}

/// Resolves a metric view element expression to the relation and
/// column it references. An unqualified plain identifier reads the
/// view's source. A qualified one reads the join it names, or the
/// source when it names the source itself. Anything computed, or
/// qualified by a name the view does not declare, is not a
/// reference this reader can key honestly, and it is skipped.
fn resolve_metric_ref(
    expr: &str,
    main_relation: &str,
    joins: &BTreeMap<String, String>,
) -> Option<(String, String)> {
    let expr = expr.trim();
    if let Some(dot) = expr.rfind('.') {
        let (qualifier, column) = (&expr[..dot], &expr[dot + 1..]);
        if !is_plain_identifier(column) {
            return None;
        }
        if let Some(relation) = joins.get(qualifier) {
            return Some((relation.clone(), column.to_string()));
        }
        let main_table = main_relation.rsplit('.').next().unwrap_or(main_relation);
        if qualifier == main_table || qualifier == main_relation {
            return Some((main_relation.to_string(), column.to_string()));
        }
        return None;
    }
    if is_plain_identifier(expr) {
        Some((main_relation.to_string(), expr.to_string()))
    } else {
        None
    }
}

/// Loads a Databricks metric view YAML definition. The view body
/// carries no name of its own, so artifacts name the source
/// relation's table segment. Fields, under the fields key in
/// specification 1.1 and the dimensions key before it, and any
/// measure whose expression is a plain reference, name columns of
/// the source or of a declared join.
fn metric_view_from_yaml(root: &Yaml, source: &str, hash: String) -> Result<Definitions, String> {
    let source_relation = root
        .get("source")
        .and_then(|v| v.as_scalar())
        .ok_or_else(|| format!("no source in {source}"))?;
    let main_relation = normalize_relation(source_relation);
    let mut joins: BTreeMap<String, String> = BTreeMap::new();
    if let Some(list) = root.get("joins").and_then(|v| v.as_list()) {
        for join in list {
            if let (Some(name), Some(joined)) = (
                join.get("name").and_then(|v| v.as_scalar()),
                join.get("source").and_then(|v| v.as_scalar()),
            ) {
                joins.insert(name.to_string(), normalize_relation(joined));
            }
        }
    }
    let model = main_relation
        .rsplit('.')
        .next()
        .unwrap_or(&main_relation)
        .to_string();
    let fields = root
        .get("fields")
        .and_then(|v| v.as_list())
        .or_else(|| root.get("dimensions").and_then(|v| v.as_list()));
    let mut references = Vec::new();
    for (elements, kind) in [
        (fields, "field"),
        (root.get("measures").and_then(|v| v.as_list()), "measure"),
    ] {
        let Some(elements) = elements else {
            continue;
        };
        for element in elements {
            let (Some(name), Some(expr)) = (
                element.get("name").and_then(|v| v.as_scalar()),
                element.get("expr").and_then(|v| v.as_scalar()),
            ) else {
                continue;
            };
            let Some((relation, column)) = resolve_metric_ref(expr, &main_relation, &joins) else {
                continue;
            };
            references.push(ColumnRef {
                artifact: format!("{model}.{kind}.{name}"),
                model: model.clone(),
                kind: kind.to_string(),
                relation,
                column,
                declared_type: None,
            });
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "databricks-metric-view".to_string(),
        source: source.to_string(),
        hash,
        models: 1,
        references,
    })
}

/// Loads a Databricks Genie space's serialized JSON. The space's
/// declared column configurations, the columns of each data source
/// table the space is configured to use, are its checkable column
/// surface. Its stored questions and benchmark answers are
/// behavioural ground truth for the auditor's grading design, not
/// upkeep references, and its free-form SQL snippets name no single
/// source table, so neither is read here.
fn genie_from_parsed(root: &Parsed, source: &str, hash: String) -> Result<Definitions, String> {
    let tables = root
        .get("data_sources")
        .and_then(|v| v.get("tables"))
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("no data_sources tables in {source}"))?;
    let mut references = Vec::new();
    for table in tables {
        let Some(identifier) = table.get("identifier").and_then(|v| v.as_str()) else {
            continue;
        };
        let relation = normalize_relation(identifier);
        let model = relation.rsplit('.').next().unwrap_or(&relation).to_string();
        let Some(configs) = table.get("column_configs").and_then(|v| v.as_arr()) else {
            continue;
        };
        for config in configs {
            let Some(name) = config.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            references.push(ColumnRef {
                artifact: format!("{model}.column.{name}"),
                model: model.clone(),
                kind: "column".to_string(),
                relation: relation.clone(),
                column: name.to_string(),
                declared_type: None,
            });
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "databricks-genie-space".to_string(),
        source: source.to_string(),
        hash,
        models: tables.len(),
        references,
    })
}

/// The column an OSI field expression references. The primary
/// expression is portable SQL whose identifiers name columns of
/// the dataset's own source, so it forms a reference only when
/// it is one plain identifier. A qualified or computed
/// expression forms none, rather than dropping a qualifier that
/// names some other relation and charging the dataset's source
/// with it.
fn osi_sql_column(sql: &str) -> Option<String> {
    let sql = sql.trim();
    if is_plain_identifier(sql) {
        Some(sql.to_string())
    } else {
        None
    }
}

/// The declared type an OSI field carries into the comparison.
/// The specification's opaque type names a type outside the
/// portable vocabulary and declares no portable type, so it
/// carries none here. Spellings are stored lowercased, as the
/// Snowflake loader stores its declared types, and a spelling
/// outside the specification's vocabulary is carried as written,
/// the family comparison folding it or matching it only against
/// itself.
fn osi_declared_type(raw: Option<&str>) -> Option<String> {
    let lowered = raw?.trim().to_lowercase();
    if lowered.is_empty() || lowered == "opaque" {
        None
    } else {
        Some(lowered)
    }
}

/// Loads an Apache Ossie (OSI) semantic model in its JSON form as
/// a definition snapshot. See `load_ossie_yaml_model` for the
/// mapping; the two forms of one model yield the same references.
pub fn load_ossie_json_model(
    text: &str,
    source: &str,
    hash: String,
) -> Result<Definitions, String> {
    let root = parse(text).ok_or_else(|| format!("definitions do not parse as JSON: {source}"))?;
    ossie_from_parsed(&root, source, hash)
}

fn ossie_from_parsed(root: &Parsed, source: &str, hash: String) -> Result<Definitions, String> {
    let datasets = root
        .get("datasets")
        .and_then(|v| v.as_arr())
        .ok_or_else(|| format!("no datasets array in {source}"))?;
    if datasets.is_empty() {
        return Err(format!("the datasets array is empty in {source}"));
    }
    let model = root
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("(unnamed)")
        .to_string();
    let mut references = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for dataset in datasets {
        let Some(dataset_name) = dataset.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(relation) = dataset
            .get("source")
            .and_then(|v| v.as_str())
            .map(normalize_relation)
        else {
            continue;
        };
        let Some(fields) = dataset.get("fields").and_then(|v| v.as_arr()) else {
            continue;
        };
        for field in fields {
            let Some(field_name) = field.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let Some(sql) = field
                .get("expression")
                .and_then(|v| v.get("sql"))
                .and_then(|v| v.as_str())
            else {
                continue;
            };
            let Some(column) = osi_sql_column(sql) else {
                continue;
            };
            let artifact = format!("{dataset_name}.field.{field_name}");
            if !seen.insert(artifact.clone()) {
                continue;
            }
            references.push(ColumnRef {
                artifact,
                model: model.clone(),
                kind: "field".to_string(),
                relation: relation.clone(),
                column,
                declared_type: osi_declared_type(field.get("datatype").and_then(|v| v.as_str())),
            });
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "ossie-semantic-model".to_string(),
        source: source.to_string(),
        hash,
        models: 1,
        references,
    })
}

/// Loads an Apache Ossie (OSI) semantic model in its YAML form as
/// a definition snapshot. The document is one model at the root.
/// Each dataset names the physical source its fields are judged
/// against, and a field whose primary expression is a plain
/// column identifier references that column of the source, with
/// the field's declared logical type riding the reference.
/// Relationships, metrics, and keys name the model's own fields
/// rather than source columns, so they are not references here.
/// Judging them is model-internal validation, not drift against
/// the live schema. The earlier array-wrapped document shape is
/// not read. The current specification accepts only the flat
/// shape and directs that wrapped documents be migrated.
/// Dataset and field names are unique within a model under the
/// specification, and a repeated artifact's first occurrence
/// stands.
pub fn load_ossie_yaml_model(
    text: &str,
    source: &str,
    hash: String,
) -> Result<Definitions, String> {
    let root =
        parse_yaml(text).ok_or_else(|| format!("definitions do not parse as YAML: {source}"))?;
    ossie_from_yaml(&root, source, hash)
}

fn ossie_from_yaml(root: &Yaml, source: &str, hash: String) -> Result<Definitions, String> {
    let datasets = root
        .get("datasets")
        .and_then(|v| v.as_list())
        .ok_or_else(|| format!("no datasets list in {source}"))?;
    if datasets.is_empty() {
        return Err(format!("the datasets list is empty in {source}"));
    }
    let model = root
        .get("name")
        .and_then(|v| v.as_scalar())
        .unwrap_or("(unnamed)")
        .to_string();
    let mut references = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for dataset in datasets {
        let Some(dataset_name) = dataset.get("name").and_then(|v| v.as_scalar()) else {
            continue;
        };
        let Some(relation) = dataset
            .get("source")
            .and_then(|v| v.as_scalar())
            .map(normalize_relation)
        else {
            continue;
        };
        let Some(fields) = dataset.get("fields").and_then(|v| v.as_list()) else {
            continue;
        };
        for field in fields {
            let Some(field_name) = field.get("name").and_then(|v| v.as_scalar()) else {
                continue;
            };
            let Some(sql) = field
                .get("expression")
                .and_then(|v| v.get("sql"))
                .and_then(|v| v.as_scalar())
            else {
                continue;
            };
            let Some(column) = osi_sql_column(sql) else {
                continue;
            };
            let artifact = format!("{dataset_name}.field.{field_name}");
            if !seen.insert(artifact.clone()) {
                continue;
            }
            references.push(ColumnRef {
                artifact,
                model: model.clone(),
                kind: "field".to_string(),
                relation: relation.clone(),
                column,
                declared_type: osi_declared_type(field.get("datatype").and_then(|v| v.as_scalar())),
            });
        }
    }
    references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
    Ok(Definitions {
        format: "ossie-semantic-model".to_string(),
        source: source.to_string(),
        hash,
        models: 1,
        references,
    })
}

/// The declared type an ontology property carries into the
/// comparison. The specification's type vocabulary is normalised
/// onto the spellings the family comparison folds, the sized
/// integer and float spellings onto their base kinds, the local
/// datetime onto datetime, the zoned datetime onto the timezone
/// spelling, and the time kinds onto time. A list form folds as
/// its element. The any type declares no constraint and carries
/// none here. The vector kinds carry the single spelling vector.
/// A spelling outside the specification's vocabulary is carried
/// as written, the family comparison folding it or matching it
/// only against itself.
fn ogs_declared_type(raw: Option<&str>) -> Option<String> {
    let owned = raw?.trim().to_lowercase().replace(' ', "");
    let mut spelling = owned.as_str();
    if spelling.is_empty() || spelling == "any" {
        return None;
    }
    while let Some(inner) = spelling
        .strip_prefix("list<")
        .and_then(|rest| rest.strip_suffix('>'))
    {
        spelling = inner;
        if spelling == "any" {
            return None;
        }
    }
    Some(match spelling {
        "integer32" | "integer16" | "integer8" => "integer".to_string(),
        "float32" => "float".to_string(),
        "localdatetime" => "datetime".to_string(),
        "zoneddatetime" => "datetimetz".to_string(),
        "localtime" | "zonedtime" => "time".to_string(),
        _ if spelling.starts_with("vector<") => "vector".to_string(),
        _ => spelling.to_string(),
    })
}

/// The references one ontology document yields, gathered with
/// duplicate artifacts refused as they arrive.
struct OgsReferences {
    model: String,
    references: Vec<ColumnRef>,
    seen: BTreeSet<String>,
}

impl OgsReferences {
    fn new(model: String) -> Self {
        OgsReferences {
            model,
            references: Vec::new(),
            seen: BTreeSet::new(),
        }
    }

    fn push(
        &mut self,
        artifact: String,
        relation: &str,
        column: &str,
        declared_type: Option<String>,
    ) {
        if !self.seen.insert(artifact.clone()) {
            return;
        }
        self.references.push(ColumnRef {
            artifact,
            model: self.model.clone(),
            kind: "property".to_string(),
            relation: relation.to_string(),
            column: column.to_string(),
            declared_type,
        });
    }

    fn finish(mut self, source: &str, hash: String) -> Definitions {
        self.references.sort_by(|a, b| a.artifact.cmp(&b.artifact));
        Definitions {
            format: "neo4j-ontology-graph-spec".to_string(),
            source: source.to_string(),
            hash,
            models: 1,
            references: self.references,
        }
    }
}

/// Whether a schema field value names the Ontology Graph
/// Specification. The sanctioned values are schema addresses,
/// which carry no whitespace; a prose annotation that merely
/// mentions the specification does not route a document here.
fn is_ogs_schema(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty()
        && !value.chars().any(char::is_whitespace)
        && value.contains("ontology-graph-spec")
}

/// Loads a Neo4j Ontology Graph Specification document in its
/// JSON form as a definition snapshot. See
/// `load_ogs_yaml_model` for the mapping; the two forms of one
/// document yield the same references.
pub fn load_ogs_json_model(text: &str, source: &str, hash: String) -> Result<Definitions, String> {
    let root = parse(text).ok_or_else(|| format!("definitions do not parse as JSON: {source}"))?;
    ogs_from_parsed(&root, source, hash)
}

fn ogs_json_property_types(owner: &Parsed) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    if let Some(properties) = owner.get("properties").and_then(|v| v.as_obj()) {
        for (name, spec) in properties {
            out.insert(
                name.clone(),
                ogs_declared_type(spec.get("type").and_then(|v| v.as_str())),
            );
        }
    }
    out
}

fn ogs_json_bindings(
    bindings: &Parsed,
    prefix: &str,
    relation: &str,
    types: Option<&BTreeMap<String, Option<String>>>,
    source: &str,
    out: &mut OgsReferences,
) -> Result<(), String> {
    let Some(map) = bindings.as_obj() else {
        return Ok(());
    };
    for (property, binding) in map {
        if binding.as_obj().is_none() {
            return Err(format!("a property binding is not a map in {source}"));
        }
        let Some(column) = binding.get("column").and_then(|v| v.as_str()) else {
            continue;
        };
        let declared = types
            .and_then(|types| types.get(property))
            .cloned()
            .flatten();
        out.push(format!("{prefix}.{property}"), relation, column, declared);
    }
    Ok(())
}

fn ogs_from_parsed(root: &Parsed, source: &str, hash: String) -> Result<Definitions, String> {
    let model = root
        .get("id")
        .and_then(|v| v.as_str())
        .or_else(|| root.get("name").and_then(|v| v.as_str()))
        .unwrap_or("(unnamed)")
        .to_string();
    let mut node_types: BTreeMap<String, BTreeMap<String, Option<String>>> = BTreeMap::new();
    if let Some(nodes) = root.get("nodes").and_then(|v| v.as_obj()) {
        for (id, node) in nodes {
            node_types.insert(id.clone(), ogs_json_property_types(node));
        }
    }
    let mut rel_types: BTreeMap<String, BTreeMap<String, Option<String>>> = BTreeMap::new();
    let mut rel_ends: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    if let Some(relationships) = root.get("relationships").and_then(|v| v.as_obj()) {
        for (id, relationship) in relationships {
            rel_types.insert(id.clone(), ogs_json_property_types(relationship));
            let from = relationship
                .get("from")
                .and_then(|v| v.get("node"))
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let to = relationship
                .get("to")
                .and_then(|v| v.get("node"))
                .and_then(|v| v.as_str())
                .map(str::to_string);
            rel_ends.insert(id.clone(), (from, to));
        }
    }
    let mut out = OgsReferences::new(model);
    if let Some(mappings) = root
        .get("extensions")
        .and_then(|v| v.get("data_source_mappings"))
    {
        let sets = mappings
            .as_obj()
            .ok_or_else(|| format!("data_source_mappings is not a map in {source}"))?;
        for set in sets.values() {
            let entries = set
                .as_arr()
                .ok_or_else(|| format!("a data_source_mappings set is not a list in {source}"))?;
            for entry in entries {
                if entry.as_obj().is_none() {
                    return Err(format!(
                        "a data_source_mappings entry is not a map in {source}"
                    ));
                }
                let Some(kind) = entry.get("type").and_then(|v| v.as_str()) else {
                    return Err(format!(
                        "a data_source_mappings entry carries no type in {source}"
                    ));
                };
                let Some(table) = entry.get("table").and_then(|v| v.as_str()) else {
                    continue;
                };
                let relation = normalize_relation(table);
                match kind {
                    "NODE" => {
                        let Some(node) = entry.get("node").and_then(|v| v.as_str()) else {
                            continue;
                        };
                        if let Some(bindings) = entry.get("properties") {
                            ogs_json_bindings(
                                bindings,
                                &format!("{node}.property"),
                                &relation,
                                node_types.get(node),
                                source,
                                &mut out,
                            )?;
                        }
                    }
                    "RELATIONSHIP" => {
                        let Some(relationship) = entry.get("relationship").and_then(|v| v.as_str())
                        else {
                            continue;
                        };
                        if let Some(bindings) = entry.get("properties") {
                            ogs_json_bindings(
                                bindings,
                                &format!("{relationship}.property"),
                                &relation,
                                rel_types.get(relationship),
                                source,
                                &mut out,
                            )?;
                        }
                        let (from, to) = rel_ends.get(relationship).cloned().unwrap_or_default();
                        if let Some(target) = entry.get("from_node") {
                            let types = from.as_ref().and_then(|id| node_types.get(id));
                            if let Some(bindings) = target.get("properties") {
                                ogs_json_bindings(
                                    bindings,
                                    &format!("{relationship}.from"),
                                    &relation,
                                    types,
                                    source,
                                    &mut out,
                                )?;
                            }
                        }
                        if let Some(target) = entry.get("to_node") {
                            let types = to.as_ref().and_then(|id| node_types.get(id));
                            if let Some(bindings) = target.get("properties") {
                                ogs_json_bindings(
                                    bindings,
                                    &format!("{relationship}.to"),
                                    &relation,
                                    types,
                                    source,
                                    &mut out,
                                )?;
                            }
                        }
                    }
                    "QUERY" => {}
                    _ => {
                        return Err(format!("an unrecognized mapping type {kind} in {source}"));
                    }
                }
            }
        }
    }
    Ok(out.finish(source, hash))
}

/// Loads a Neo4j Ontology Graph Specification document in its
/// YAML form as a definition snapshot. The document is one
/// ontology at the root, its nodes and relationships declaring
/// properties in the specification's type vocabulary, and its
/// data source mappings under extensions binding those
/// properties to columns of named tables. Each property binding
/// in a node or relationship mapping forms a reference judged
/// against the live schema at the mapping's table, with the
/// bound property's declared type riding the reference. A
/// relationship mapping's endpoint bindings form references of
/// the same kind against the relationship's table. A query
/// mapping binds no properties and forms none. Constraints,
/// indexes, display matter, and the tables' own column lists are
/// not references here; the tables declare what the ontology
/// believes about its sources, and judging that belief against
/// the ontology is definition-internal grading, not drift
/// against the live schema. The implementation reads the shape
/// specification 1.1.0 pins; the document's own version field is
/// the author's label and is never consulted, as with the Ossie
/// loader. A binding whose property the graph side does not
/// declare still forms its reference by column, the mapping
/// being the document's operative claim about its source, with
/// no declared type to carry. Mapping entries and property
/// bindings written in shapes the mapping does not sanction are
/// refused by name rather than dropped, the mappings being this
/// loader's read surface. Sets are walked in name order in both
/// forms, a repeated set name's last occurrence standing, so
/// the two forms resolve a conflicting binding the same way.
/// Property and endpoint names are the document's own, and a
/// repeated artifact's first occurrence stands.
pub fn load_ogs_yaml_model(text: &str, source: &str, hash: String) -> Result<Definitions, String> {
    let root =
        parse_yaml(text).ok_or_else(|| format!("definitions do not parse as YAML: {source}"))?;
    ogs_from_yaml(&root, source, hash)
}

fn ogs_yaml_property_types(owner: &Yaml) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    if let Some(Yaml::Map(properties)) = owner.get("properties") {
        for (name, spec) in properties {
            out.insert(
                name.clone(),
                ogs_declared_type(spec.get("type").and_then(|v| v.as_scalar())),
            );
        }
    }
    out
}

fn ogs_yaml_bindings(
    bindings: &Yaml,
    prefix: &str,
    relation: &str,
    types: Option<&BTreeMap<String, Option<String>>>,
    source: &str,
    out: &mut OgsReferences,
) -> Result<(), String> {
    let Yaml::Map(map) = bindings else {
        return Ok(());
    };
    for (property, binding) in map {
        if !matches!(binding, Yaml::Map(_)) {
            return Err(format!("a property binding is not a map in {source}"));
        }
        let Some(column) = binding.get("column").and_then(|v| v.as_scalar()) else {
            continue;
        };
        let declared = types
            .and_then(|types| types.get(property))
            .cloned()
            .flatten();
        out.push(format!("{prefix}.{property}"), relation, column, declared);
    }
    Ok(())
}

fn ogs_from_yaml(root: &Yaml, source: &str, hash: String) -> Result<Definitions, String> {
    let model = root
        .get("id")
        .and_then(|v| v.as_scalar())
        .or_else(|| root.get("name").and_then(|v| v.as_scalar()))
        .unwrap_or("(unnamed)")
        .to_string();
    let mut node_types: BTreeMap<String, BTreeMap<String, Option<String>>> = BTreeMap::new();
    if let Some(Yaml::Map(nodes)) = root.get("nodes") {
        for (id, node) in nodes {
            node_types.insert(id.clone(), ogs_yaml_property_types(node));
        }
    }
    let mut rel_types: BTreeMap<String, BTreeMap<String, Option<String>>> = BTreeMap::new();
    let mut rel_ends: BTreeMap<String, (Option<String>, Option<String>)> = BTreeMap::new();
    if let Some(Yaml::Map(relationships)) = root.get("relationships") {
        for (id, relationship) in relationships {
            rel_types.insert(id.clone(), ogs_yaml_property_types(relationship));
            let from = relationship
                .get("from")
                .and_then(|v| v.get("node"))
                .and_then(|v| v.as_scalar())
                .map(str::to_string);
            let to = relationship
                .get("to")
                .and_then(|v| v.get("node"))
                .and_then(|v| v.as_scalar())
                .map(str::to_string);
            rel_ends.insert(id.clone(), (from, to));
        }
    }
    let mut out = OgsReferences::new(model);
    if let Some(mappings) = root
        .get("extensions")
        .and_then(|v| v.get("data_source_mappings"))
    {
        let Yaml::Map(sets) = mappings else {
            return Err(format!("data_source_mappings is not a map in {source}"));
        };
        // Sets are walked in name order with a repeated name's
        // last occurrence standing, as the JSON form's parser
        // keeps them, so the two forms of one document yield the
        // same references even where bindings conflict.
        let mut by_name: BTreeMap<&str, &Yaml> = BTreeMap::new();
        for (name, set) in sets {
            by_name.insert(name.as_str(), set);
        }
        for set in by_name.into_values() {
            let Some(entries) = set.as_list() else {
                return Err(format!(
                    "a data_source_mappings set is not a list in {source}"
                ));
            };
            for entry in entries {
                if !matches!(entry, Yaml::Map(_)) {
                    return Err(format!(
                        "a data_source_mappings entry is not a map in {source}"
                    ));
                }
                let Some(kind) = entry.get("type").and_then(|v| v.as_scalar()) else {
                    return Err(format!(
                        "a data_source_mappings entry carries no type in {source}"
                    ));
                };
                let Some(table) = entry.get("table").and_then(|v| v.as_scalar()) else {
                    continue;
                };
                let relation = normalize_relation(table);
                match kind {
                    "NODE" => {
                        let Some(node) = entry.get("node").and_then(|v| v.as_scalar()) else {
                            continue;
                        };
                        if let Some(bindings) = entry.get("properties") {
                            ogs_yaml_bindings(
                                bindings,
                                &format!("{node}.property"),
                                &relation,
                                node_types.get(node),
                                source,
                                &mut out,
                            )?;
                        }
                    }
                    "RELATIONSHIP" => {
                        let Some(relationship) =
                            entry.get("relationship").and_then(|v| v.as_scalar())
                        else {
                            continue;
                        };
                        if let Some(bindings) = entry.get("properties") {
                            ogs_yaml_bindings(
                                bindings,
                                &format!("{relationship}.property"),
                                &relation,
                                rel_types.get(relationship),
                                source,
                                &mut out,
                            )?;
                        }
                        let (from, to) = rel_ends.get(relationship).cloned().unwrap_or_default();
                        if let Some(target) = entry.get("from_node") {
                            let types = from.as_ref().and_then(|id| node_types.get(id));
                            if let Some(bindings) = target.get("properties") {
                                ogs_yaml_bindings(
                                    bindings,
                                    &format!("{relationship}.from"),
                                    &relation,
                                    types,
                                    source,
                                    &mut out,
                                )?;
                            }
                        }
                        if let Some(target) = entry.get("to_node") {
                            let types = to.as_ref().and_then(|id| node_types.get(id));
                            if let Some(bindings) = target.get("properties") {
                                ogs_yaml_bindings(
                                    bindings,
                                    &format!("{relationship}.to"),
                                    &relation,
                                    types,
                                    source,
                                    &mut out,
                                )?;
                            }
                        }
                    }
                    "QUERY" => {}
                    _ => {
                        return Err(format!("an unrecognized mapping type {kind} in {source}"));
                    }
                }
            }
        }
    }
    Ok(out.finish(source, hash))
}

/// Loads a JSON definition snapshot, routing on the document's own
/// keys. A document with data sources is a Genie space; a document
/// with semantic models is a dbt manifest; a document with a
/// datasets array is an Apache Ossie semantic model; a document
/// whose schema field names the Neo4j Ontology Graph
/// Specification is an ontology document.
pub fn load_json_definitions(
    text: &str,
    source: &str,
    hash: String,
) -> Result<Definitions, String> {
    let root = parse(text).ok_or_else(|| format!("definitions do not parse as JSON: {source}"))?;
    if root.get("data_sources").is_some() {
        genie_from_parsed(&root, source, hash)
    } else if root.get("semantic_models").is_some() {
        dbt_from_parsed(&root, source, hash)
    } else if root.get("datasets").is_some() {
        ossie_from_parsed(&root, source, hash)
    } else if root
        .get("schema")
        .and_then(|v| v.as_str())
        .is_some_and(is_ogs_schema)
    {
        ogs_from_parsed(&root, source, hash)
    } else {
        Err(format!("unrecognized JSON definition shape in {source}"))
    }
}

/// Loads a YAML definition snapshot, routing on the document's own
/// keys. A document with a datasets list is an Apache Ossie
/// semantic model; a document with a tables list is a Snowflake
/// semantic view; a document with a source is a Databricks metric
/// view; a document whose schema field names the Neo4j Ontology
/// Graph Specification is an ontology document. The ontology
/// branch stands last among the keyed shapes because an ontology
/// document carries none of their root keys, while an annotated
/// export of theirs might carry a schema field.
pub fn load_yaml_definitions(
    text: &str,
    source: &str,
    hash: String,
) -> Result<Definitions, String> {
    let root =
        parse_yaml(text).ok_or_else(|| format!("definitions do not parse as YAML: {source}"))?;
    if root.get("datasets").is_some() {
        ossie_from_yaml(&root, source, hash)
    } else if root.get("tables").and_then(|v| v.as_list()).is_some() {
        snowflake_from_yaml(&root, source, hash)
    } else if root.get("source").and_then(|v| v.as_scalar()).is_some() {
        metric_view_from_yaml(&root, source, hash)
    } else if root
        .get("schema")
        .and_then(|v| v.as_scalar())
        .is_some_and(is_ogs_schema)
    {
        ogs_from_yaml(&root, source, hash)
    } else {
        Err(format!("unrecognized YAML definition shape in {source}"))
    }
}

/// The report of one drift check.
#[derive(Debug, Clone)]
pub struct DriftReport {
    /// The check's run identifier, derived from both snapshot
    /// hashes, the as-of instant, and the auditor.
    pub run_id: String,
    /// The pinned as-of instant.
    pub as_of: String,
    /// The auditor that computed the findings.
    pub auditor: String,
    /// The definition snapshot's format.
    pub definitions_format: String,
    /// The definition snapshot's hash.
    pub definitions_hash: String,
    /// The live schema snapshot's hash.
    pub live_hash: String,
    /// Semantic models in the definition snapshot.
    pub models: usize,
    /// Column references checked.
    pub references: usize,
    /// The auditor's findings, in rule and artifact order.
    pub findings: Vec<DriftFinding>,
    /// Queue items still holding after the merge, in work order.
    pub queue: Vec<QueueItem>,
    /// Items this check raised for the first time.
    pub raised: usize,
    /// Items this check closed on observed evidence.
    pub closed: usize,
    /// Notes for the report's reader.
    pub notes: Vec<String>,
    /// Writes this check performed, in apply mode.
    pub actions: Vec<String>,
}

impl DriftReport {
    /// Renders the report as deterministic JSON.
    pub fn to_json(&self) -> String {
        Json::obj(vec![
            ("actions", Json::strings(&self.actions)),
            ("as_of", Json::Str(self.as_of.clone())),
            ("auditor", Json::Str(self.auditor.clone())),
            ("closed", Json::Int(self.closed as i64)),
            (
                "definitions",
                Json::obj(vec![
                    ("format", Json::Str(self.definitions_format.clone())),
                    ("hash", Json::Str(self.definitions_hash.clone())),
                    ("models", Json::Int(self.models as i64)),
                    ("references", Json::Int(self.references as i64)),
                ]),
            ),
            (
                "findings",
                Json::Arr(self.findings.iter().map(finding_json).collect()),
            ),
            ("live_hash", Json::Str(self.live_hash.clone())),
            ("notes", Json::strings(&self.notes)),
            (
                "queue",
                Json::Arr(self.queue.iter().map(queue_item_json).collect()),
            ),
            (
                "queue_schema_version",
                Json::Str(QUEUE_SCHEMA_VERSION.to_string()),
            ),
            ("raised", Json::Int(self.raised as i64)),
            ("run_id", Json::Str(self.run_id.clone())),
            ("schema", Json::Str(DRIFT_SCHEMA_VERSION.to_string())),
        ])
        .render()
    }

    /// Renders the report as Markdown.
    pub fn to_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("# Drift check {}\n\n", self.run_id));
        out.push_str(&format!(
            "As of {}. Auditor {}. Definitions {} ({} models, {} references). Live schema {}.\n\n",
            self.as_of,
            self.auditor,
            self.definitions_hash,
            self.models,
            self.references,
            self.live_hash
        ));
        out.push_str("## Findings\n\n");
        if self.findings.is_empty() {
            out.push_str("None.\n\n");
        }
        for finding in &self.findings {
            out.push_str(&format!(
                "- {} on {} ({})\n",
                finding.rule_id,
                finding.artifact,
                finding.severity.as_str()
            ));
        }
        if !self.findings.is_empty() {
            out.push('\n');
        }
        out.push_str("## Queue\n\n");
        if self.queue.is_empty() {
            out.push_str("No open items.\n\n");
        }
        for item in &self.queue {
            out.push_str(&format!(
                "- {} {} [{}; first raised {}; last confirmed {}]\n",
                item.concept,
                item.reason,
                item.state.as_str(),
                item.first_raised,
                item.last_confirmed
            ));
        }
        if !self.queue.is_empty() {
            out.push('\n');
        }
        out.push_str(&format!(
            "Raised {} new items; closed {} items.\n",
            self.raised, self.closed
        ));
        // The closing sections mirror the upkeep report's: what
        // the check wrote, then its notes, so the printed record
        // carries the baseline note that qualifies the closed
        // count above instead of dropping it.
        out.push_str("\n## Actions\n\n");
        for action in &self.actions {
            out.push_str(&format!("- {action}\n"));
        }
        out.push_str("\n## Notes\n\n");
        for note in &self.notes {
            out.push_str(&format!("- {note}\n"));
        }
        out
    }
}

fn finding_json(finding: &DriftFinding) -> Json {
    Json::obj(vec![
        ("artifact", Json::Str(finding.artifact.clone())),
        (
            "evidence",
            Json::Obj(
                finding
                    .evidence
                    .iter()
                    .map(|(k, v)| (k.clone(), Json::Str(v.clone())))
                    .collect(),
            ),
        ),
        ("rule_id", Json::Str(finding.rule_id.clone())),
        ("severity", Json::Str(finding.severity.as_str().to_string())),
    ])
}

/// Runs one drift check strictly in memory over exported definition and live schema strings.
/// Returns the deterministic [`DriftReport`] alongside the rendered `drift-queue.json` twin.
pub fn run_drift_check_in_memory(
    definitions_name: &str,
    definitions_text: &str,
    live_text: &str,
    prev_queue_json: Option<&str>,
    as_of: &str,
    auditor: &dyn DriftAuditor,
) -> Result<(DriftReport, String), String> {
    parse_timestamp(as_of).ok_or_else(|| format!("as-of instant does not parse: {as_of}"))?;
    let definitions_hash = sha256_hex(definitions_text.as_bytes());
    let live_hash = sha256_hex(live_text.as_bytes());
    let trimmed_defs = definitions_text.trim_start();
    let is_yaml = definitions_name.ends_with(".yaml")
        || definitions_name.ends_with(".yml")
        || (!trimmed_defs.starts_with('{') && !trimmed_defs.starts_with('['));
    let definitions = if is_yaml {
        load_yaml_definitions(definitions_text, definitions_name, definitions_hash)?
    } else {
        load_json_definitions(definitions_text, definitions_name, definitions_hash)?
    };
    let live = load_live_schema(live_text, "live-schema.json", live_hash)?;
    let run_id = format!(
        "run-{}",
        &sha256_hex(
            format!(
                "{}|{}|{as_of}|{}",
                definitions.hash,
                live.hash,
                auditor.name()
            )
            .as_bytes()
        )[..12]
    );
    let findings = auditor.audit(&definitions, &live);
    let mut fresh = Vec::new();
    for finding in &findings {
        let mut item = QueueItem::new(
            finding.artifact.clone(),
            DEFINITION_DRIFT,
            finding.evidence.clone(),
            &run_id,
        );
        item.source_path = definitions.source.clone();
        item.source_hash = definitions.hash.clone();
        item.priority = match finding.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        };
        fresh.push(item);
    }
    let previous = prev_queue_json
        .map(load_drift_queue_str)
        .unwrap_or_default();
    let mut notes = Vec::new();
    if previous.is_empty() {
        notes
            .push("no previous drift queue; this check establishes the drift baseline".to_string());
    }
    let (mut queue, raised, closed) = merge_queue(fresh, previous, &run_id);
    sort_queue(&mut queue);
    let queue_json = render_queue_json(as_of, &run_id, &queue);
    let report = DriftReport {
        run_id,
        as_of: as_of.to_string(),
        auditor: auditor.name().to_string(),
        definitions_format: definitions.format,
        definitions_hash: definitions.hash,
        live_hash: live.hash,
        models: definitions.models,
        references: definitions.references.len(),
        findings,
        queue,
        raised,
        closed,
        notes,
        actions: Vec::new(),
    };
    Ok((report, queue_json))
}

/// Runs one drift check over a definition snapshot and a live
/// schema snapshot. The state directory holds the drift queue and
/// check state between runs; a dry run reads them and writes
/// nothing.
pub fn run_drift_check(
    definitions_path: &Path,
    live_path: &Path,
    state_dir: &Path,
    as_of: &str,
    auditor: &dyn DriftAuditor,
    mode: Mode,
) -> Result<DriftReport, String> {
    parse_timestamp(as_of).ok_or_else(|| format!("as-of instant does not parse: {as_of}"))?;
    let definitions_label = definitions_path.to_string_lossy().into_owned();
    let live_label = live_path.to_string_lossy().into_owned();
    let definitions_bytes = std::fs::read(definitions_path)
        .map_err(|e| format!("cannot read definitions at {definitions_label}: {e}"))?;
    let live_bytes = std::fs::read(live_path)
        .map_err(|e| format!("cannot read live schema at {live_label}: {e}"))?;
    let definitions_hash = sha256_hex(&definitions_bytes);
    let live_hash = sha256_hex(&live_bytes);
    let definitions_text = String::from_utf8(definitions_bytes)
        .map_err(|_| format!("definitions are not UTF-8: {definitions_label}"))?;
    let live_text = String::from_utf8(live_bytes)
        .map_err(|_| format!("live schema is not UTF-8: {live_label}"))?;
    let definitions = match definitions_path.extension().and_then(|e| e.to_str()) {
        Some("yaml") | Some("yml") => {
            load_yaml_definitions(&definitions_text, &definitions_label, definitions_hash)?
        }
        _ => load_json_definitions(&definitions_text, &definitions_label, definitions_hash)?,
    };
    let live = load_live_schema(&live_text, &live_label, live_hash)?;
    let run_id = format!(
        "run-{}",
        &sha256_hex(
            format!(
                "{}|{}|{as_of}|{}",
                definitions.hash,
                live.hash,
                auditor.name()
            )
            .as_bytes()
        )[..12]
    );
    let findings = auditor.audit(&definitions, &live);
    let mut fresh = Vec::new();
    for finding in &findings {
        let mut item = QueueItem::new(
            finding.artifact.clone(),
            DEFINITION_DRIFT,
            finding.evidence.clone(),
            &run_id,
        );
        item.source_path = definitions.source.clone();
        item.source_hash = definitions.hash.clone();
        item.priority = match finding.severity {
            Severity::Error => 1,
            Severity::Warning => 2,
        };
        fresh.push(item);
    }
    let previous = load_drift_queue(state_dir);
    let mut notes = Vec::new();
    if previous.is_empty() {
        notes
            .push("no previous drift queue; this check establishes the drift baseline".to_string());
    }
    let (mut queue, raised, closed) = merge_queue(fresh, previous, &run_id);
    sort_queue(&mut queue);
    let mut report = DriftReport {
        run_id: run_id.clone(),
        as_of: as_of.to_string(),
        auditor: auditor.name().to_string(),
        definitions_format: definitions.format.clone(),
        definitions_hash: definitions.hash.clone(),
        live_hash: live.hash.clone(),
        models: definitions.models,
        references: definitions.references.len(),
        findings,
        queue,
        raised,
        closed,
        notes,
        actions: Vec::new(),
    };
    if matches!(mode, Mode::Apply) {
        write_drift_state(state_dir, &report)?;
        report
            .actions
            .push("drift queue and check state written".to_string());
    }
    Ok(report)
}

/// Loads the drift queue as the previous check left it. Only the
/// fields the merge preserves are read.
fn load_drift_queue(state_dir: &Path) -> Vec<QueueItem> {
    let path = state_dir.join("drift-queue.json");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    load_drift_queue_str(&text)
}

fn load_drift_queue_str(text: &str) -> Vec<QueueItem> {
    let Some(root) = parse(text) else {
        return Vec::new();
    };
    let Some(items) = root.get("items").and_then(|v| v.as_arr()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in items {
        let (Some(concept), Some(reason)) = (
            entry.get("concept").and_then(|v| v.as_str()),
            entry.get("reason").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        let mut item = QueueItem::new(concept.to_string(), reason, Vec::new(), "");
        if let Some(first) = entry.get("first_raised").and_then(|v| v.as_str()) {
            item.first_raised = first.to_string();
        }
        if let Some(state) = entry
            .get("state")
            .and_then(|v| v.as_str())
            .and_then(QueueState::from_name)
        {
            item.state = state;
        }
        out.push(item);
    }
    out
}

/// Writes the drift queue and check state in apply mode.
fn write_drift_state(state_dir: &Path, report: &DriftReport) -> Result<(), String> {
    std::fs::create_dir_all(state_dir)
        .map_err(|e| format!("cannot create state directory {}: {e}", state_dir.display()))?;
    let queue_json = render_queue_json(&report.as_of, &report.run_id, &report.queue);
    write_durably(&state_dir.join("drift-queue.json"), &queue_json)
        .map_err(|e| format!("cannot write drift queue: {e}"))?;
    write_durably(&state_dir.join("drift-queue.md"), &report.to_markdown())
        .map_err(|e| format!("cannot write drift queue markdown: {e}"))?;
    let state_json = Json::obj(vec![
        ("as_of", Json::Str(report.as_of.clone())),
        ("auditor", Json::Str(report.auditor.clone())),
        (
            "definitions_hash",
            Json::Str(report.definitions_hash.clone()),
        ),
        ("live_hash", Json::Str(report.live_hash.clone())),
        ("run_id", Json::Str(report.run_id.clone())),
        ("schema", Json::Str(DRIFT_SCHEMA_VERSION.to_string())),
    ])
    .render();
    write_durably(&state_dir.join("drift-state.json"), &state_json)
        .map_err(|e| format!("cannot write drift state: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        DriftAuditor, StubDriftAuditor, load_dbt_manifest, load_json_definitions, load_live_schema,
        load_ogs_json_model, load_ogs_yaml_model, load_ossie_json_model, load_ossie_yaml_model,
        load_snowflake_view, load_yaml_definitions,
    };

    const MANIFEST: &str = r#"{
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

    const LIVE: &str = r#"{
      "tables": {
        "analytics.orders": {
          "columns": [
            {"name": "order_id", "type": "integer"},
            {"name": "channel", "type": "text"},
            {"name": "orderdate", "type": "date"}
          ]
        }
      }
    }"#;

    fn fixtures() -> (super::Definitions, super::LiveSchema) {
        let definitions = load_dbt_manifest(MANIFEST, "manifest.json", "d".to_string()).unwrap();
        let live = load_live_schema(LIVE, "live.json", "l".to_string()).unwrap();
        (definitions, live)
    }

    #[test]
    fn the_stub_finds_the_missing_column_and_the_rename_candidate() {
        let (definitions, live) = fixtures();
        assert_eq!(definitions.references.len(), 4);
        let findings = StubDriftAuditor.audit(&definitions, &live);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].rule_id, "AW-DRF-01");
        assert_eq!(findings[0].artifact, "orders.measure.revenue");
        assert_eq!(findings[1].rule_id, "AW-DRF-02");
        assert_eq!(findings[1].artifact, "orders.dimension.ordered_on");
        assert!(
            findings[1]
                .evidence
                .iter()
                .any(|(k, v)| k == "candidate" && v == "orderdate")
        );
    }

    #[test]
    fn a_missing_relation_is_a_defect() {
        let (definitions, _) = fixtures();
        let live = load_live_schema(r#"{"tables": {}}"#, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        assert_eq!(findings.len(), 4);
        assert!(findings.iter().all(|f| f.rule_id == "AW-DRF-01"));
    }

    const VIEW: &str = r#"name: sales_view
tables:
  - name: orders
    base_table:
      database: ANALYTICS
      schema: PUBLIC
      table: ORDERS
    dimensions:
      - name: channel
        expr: channel
        data_type: text
    time_dimensions:
      - name: ordered_on
        expr: order_date
        data_type: date
    facts:
      - name: amount_fact
        expr: amount
        data_type: number
    metrics:
      - name: revenue
        expr: SUM(amount_fact)
"#;

    const VIEW_LIVE: &str = r#"{
      "tables": {
        "ANALYTICS.PUBLIC.ORDERS": {
          "columns": [
            {"name": "channel", "type": "TEXT"},
            {"name": "orderdate", "type": "DATE"},
            {"name": "amount", "type": "TEXT"}
          ]
        }
      }
    }"#;

    #[test]
    fn the_snowflake_view_yields_typed_references_and_type_drift() {
        let definitions = load_snowflake_view(VIEW, "view.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "snowflake-semantic-view");
        assert_eq!(definitions.models, 1);
        // The metric composes a fact and is not a reference.
        assert_eq!(definitions.references.len(), 3);
        let fact = definitions
            .references
            .iter()
            .find(|r| r.artifact == "orders.fact.amount_fact")
            .unwrap();
        assert_eq!(fact.relation, "ANALYTICS.PUBLIC.ORDERS");
        assert_eq!(fact.declared_type.as_deref(), Some("number"));
        let live = load_live_schema(VIEW_LIVE, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].rule_id, "AW-DRF-02");
        assert_eq!(findings[0].artifact, "orders.time_dimension.ordered_on");
        assert_eq!(findings[1].rule_id, "AW-DRF-03");
        assert_eq!(findings[1].artifact, "orders.fact.amount_fact");
        assert!(
            findings[1]
                .evidence
                .iter()
                .any(|(k, v)| k == "live_type" && v == "TEXT")
        );
    }

    const METRIC_VIEW: &str = r#"version: 1.1
source: main.sales.orders
filter: "order_date >= '2024-01-01'"
fields:
  - name: channel
    expr: channel
  - name: ordered_on
    expr: order_date
  - name: region
    expr: customers.region
joins:
  - name: customers
    source: main.sales.customers
    on: orders.customer_id = customers.id
measures:
  - name: revenue
    expr: SUM(amount)
"#;

    const METRIC_LIVE: &str = r#"{
      "tables": {
        "main.sales.orders": {"columns": [{"name": "channel", "type": "text"}, {"name": "orderdate", "type": "date"}]},
        "main.sales.customers": {"columns": [{"name": "region", "type": "text"}]}
      }
    }"#;

    #[test]
    fn the_metric_view_routes_by_shape_and_resolves_joins() {
        let definitions = load_yaml_definitions(METRIC_VIEW, "view.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "databricks-metric-view");
        // The aggregate measure is computed and not a reference.
        assert_eq!(definitions.references.len(), 3);
        let region = definitions
            .references
            .iter()
            .find(|r| r.artifact == "orders.field.region")
            .unwrap();
        assert_eq!(region.relation, "main.sales.customers");
        let live = load_live_schema(METRIC_LIVE, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, "AW-DRF-02");
        assert_eq!(findings[0].artifact, "orders.field.ordered_on");
    }

    const GENIE: &str = r#"{
      "version": 2,
      "data_sources": {"tables": [
        {"identifier": "main.sales.orders", "column_configs": [{"name": "order_id"}, {"name": "amount"}]},
        {"identifier": "main.sales.customers", "column_configs": [{"name": "region"}]}
      ]},
      "benchmarks": {"questions": []}
    }"#;

    const GENIE_LIVE: &str = r#"{
      "tables": {
        "main.sales.orders": {"columns": [{"name": "order_id", "type": "integer"}]},
        "main.sales.customers": {"columns": [{"name": "region", "type": "text"}]}
      }
    }"#;

    #[test]
    fn the_genie_space_routes_by_shape_and_reads_column_configs() {
        let definitions = load_json_definitions(GENIE, "space.json", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "databricks-genie-space");
        assert_eq!(definitions.models, 2);
        assert_eq!(definitions.references.len(), 3);
        let live = load_live_schema(GENIE_LIVE, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, "AW-DRF-01");
        assert_eq!(findings[0].artifact, "orders.column.amount");
    }

    #[test]
    fn tab_indented_yaml_is_refused_whole() {
        let bad = "tables:\n\t- name: orders\n";
        assert!(load_snowflake_view(bad, "view.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn computed_expressions_are_not_column_references() {
        let manifest = r#"{"semantic_models": [{"name": "m", "node_relation": {"relation_name": "t"}, "measures": [{"name": "x", "agg": "sum", "expr": "amount * 2"}]}]}"#;
        let definitions = load_dbt_manifest(manifest, "m.json", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 0);
    }

    const OSSIE_YAML: &str = r#"version: 0.3.0.dev0
name: sales_analytics
datasets:
  - name: orders
    source: sales.public.orders
    primary_key: [order_id]
    fields:
      - name: order_id
        expression:
          sql: order_id
        datatype: Integer
      - name: amount
        expression:
          sql: amount
        datatype: Decimal
      - name: placed_at
        expression:
          sql: placed_at
        datatype: DateTimeTz
      - name: total
        expression:
          sql: amount * quantity
        datatype: Decimal
      - name: region_code
        expression:
          dialects:
            - dialect: SNOWFLAKE
              expression: region_code
      - name: payload
        expression:
          sql: payload
        datatype: Opaque
    metrics:
      - name: total_amount
        expression:
          sql: SUM(amount)
  - name: customers
    source: sales.public.customers
    fields:
      - name: id
        expression:
          sql: id
        datatype: Integer
relationships:
  - name: orders_to_customers
    from: orders
    to: customers
    from_columns: [customer_id]
    to_columns: [id]
metrics:
  - name: revenue_per_customer
    expression:
      sql: SUM(orders.amount) / COUNT(DISTINCT customers.id)
"#;

    const OSSIE_JSON: &str = r#"{
      "version": "0.3.0.dev0",
      "name": "sales_analytics",
      "datasets": [
        {"name": "orders", "source": "sales.public.orders", "fields": [
          {"name": "order_id", "expression": {"sql": "order_id"}, "datatype": "Integer"},
          {"name": "amount", "expression": {"sql": "amount"}, "datatype": "Decimal"},
          {"name": "placed_at", "expression": {"sql": "placed_at"}, "datatype": "DateTimeTz"},
          {"name": "total", "expression": {"sql": "amount * quantity"}, "datatype": "Decimal"},
          {"name": "region_code", "expression": {"dialects": [{"dialect": "SNOWFLAKE", "expression": "region_code"}]}},
          {"name": "payload", "expression": {"sql": "payload"}, "datatype": "Opaque"}
        ]},
        {"name": "customers", "source": "sales.public.customers", "fields": [
          {"name": "id", "expression": {"sql": "id"}, "datatype": "Integer"}
        ]}
      ]
    }"#;

    const OSSIE_LIVE: &str = r#"{
      "tables": {
        "sales.public.orders": {"columns": [
          {"name": "order_id", "type": "INTEGER"},
          {"name": "amount", "type": "TEXT"},
          {"name": "placed_at", "type": "TIMESTAMP_NTZ"},
          {"name": "payload", "type": "BINARY"}
        ]}
      }
    }"#;

    #[test]
    fn the_ossie_model_routes_by_shape_and_reads_dataset_fields() {
        let definitions = load_yaml_definitions(OSSIE_YAML, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "ossie-semantic-model");
        assert_eq!(definitions.models, 1);
        // The computed field, the dialects-only field, the metrics,
        // and the relationship name fields, not source columns.
        assert_eq!(definitions.references.len(), 5);
        let amount = definitions
            .references
            .iter()
            .find(|r| r.artifact == "orders.field.amount")
            .unwrap();
        assert_eq!(amount.model, "sales_analytics");
        assert_eq!(amount.relation, "sales.public.orders");
        assert_eq!(amount.column, "amount");
        assert_eq!(amount.declared_type.as_deref(), Some("decimal"));
        let placed = definitions
            .references
            .iter()
            .find(|r| r.artifact == "orders.field.placed_at")
            .unwrap();
        assert_eq!(placed.declared_type.as_deref(), Some("datetimetz"));
        let payload = definitions
            .references
            .iter()
            .find(|r| r.artifact == "orders.field.payload")
            .unwrap();
        assert_eq!(payload.declared_type, None);
    }

    #[test]
    fn the_ossie_json_form_yields_the_yaml_forms_references() {
        let yaml = load_ossie_yaml_model(OSSIE_YAML, "model.yaml", "d".to_string()).unwrap();
        let direct = load_ossie_json_model(OSSIE_JSON, "model.json", "d".to_string()).unwrap();
        assert_eq!(direct.format, "ossie-semantic-model");
        assert_eq!(direct.models, 1);
        assert_eq!(direct.references, yaml.references);
        let routed = load_json_definitions(OSSIE_JSON, "model.json", "d".to_string()).unwrap();
        assert_eq!(routed.format, "ossie-semantic-model");
        assert_eq!(routed.references, yaml.references);
    }

    #[test]
    fn the_ossie_model_audits_against_the_live_schema() {
        let definitions = load_ossie_yaml_model(OSSIE_YAML, "model.yaml", "d".to_string()).unwrap();
        let live = load_live_schema(OSSIE_LIVE, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        // The customers relation is absent whole; the amount column
        // stands under a text type against a declared decimal. The
        // timezone datetime folds to the timestamp family and the
        // opaque field declares no type, so neither is charged.
        assert_eq!(findings.len(), 2);
        assert_eq!(findings[0].rule_id, "AW-DRF-01");
        assert_eq!(findings[0].artifact, "customers.field.id");
        assert_eq!(findings[1].rule_id, "AW-DRF-03");
        assert_eq!(findings[1].artifact, "orders.field.amount");
    }

    #[test]
    fn the_array_wrapped_ossie_shape_is_not_read() {
        let json = r#"{"semantic_model": [{"name": "m", "datasets": []}]}"#;
        assert!(load_json_definitions(json, "model.json", "d".to_string()).is_err());
        let yaml = "semantic_model:\n  - name: m\n";
        assert!(load_yaml_definitions(yaml, "model.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn a_flow_style_expression_still_forms_its_reference() {
        let yaml = r#"version: 0.3.0.dev0
name: flow_model
datasets:
  - name: orders
    source: sales.public.orders
    fields:
      - name: amount
        expression: {sql: amount}
        datatype: Decimal
        dimension: {}
"#;
        let definitions = load_yaml_definitions(yaml, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(definitions.references[0].artifact, "orders.field.amount");
        assert_eq!(definitions.references[0].column, "amount");
    }

    #[test]
    fn an_empty_datasets_array_is_refused() {
        let json = r#"{"version": "0.3.0.dev0", "name": "m", "datasets": []}"#;
        assert!(load_json_definitions(json, "model.json", "d".to_string()).is_err());
        let yaml = "version: 0.3.0.dev0\nname: m\ndatasets: []\n";
        assert!(load_yaml_definitions(yaml, "model.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn a_hybrid_yaml_document_routes_to_the_ossie_shape() {
        let yaml = r#"name: hybrid
datasets:
  - name: orders
    source: sales.public.orders
    fields:
      - name: amount
        expression:
          sql: amount
tables:
  - name: other
"#;
        let definitions = load_yaml_definitions(yaml, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "ossie-semantic-model");
        assert_eq!(definitions.references.len(), 1);
    }

    #[test]
    fn ossie_edge_shapes_are_judged_as_written() {
        // A nameless model still checks, under the unnamed label. A
        // dataset with no source contributes nothing. A qualified
        // expression forms no reference. A repeated artifact's
        // first occurrence stands.
        let json = r#"{
          "datasets": [
            {"name": "orders", "source": "sales.public.orders", "fields": [
              {"name": "amount", "expression": {"sql": "amount"}},
              {"name": "amount", "expression": {"sql": "amount"}},
              {"name": "distant", "expression": {"sql": "other.amount"}}
            ]},
            {"name": "ghost", "fields": [
              {"name": "id", "expression": {"sql": "id"}}
            ]}
          ]
        }"#;
        let definitions = load_ossie_json_model(json, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(definitions.references[0].artifact, "orders.field.amount");
        assert_eq!(definitions.references[0].model, "(unnamed)");
    }

    const OGS_YAML: &str = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
version: "1"
id: "shop"
nodes:
  customer:
    labels:
      identifier: "Customer"
    properties:
      id: { type: "STRING" }
      name: { type: "STRING" }
      embedding: { type: "VECTOR<FLOAT32>", dimension: 3 }
  order:
    labels:
      identifier: "Order"
    properties:
      id: { type: "STRING" }
      placedAt: { type: "ZONED DATETIME" }
relationships:
  placed:
    type: "PLACED"
    from: { node: "customer" }
    to: { node: "order" }
    properties:
      channel: { type: "STRING" }
extensions:
  data_source_mappings:
    initial-load:
      - type: "NODE"
        node: "customer"
        table: "customers"
        properties:
          id: { column: "customer_id" }
          name: { column: "full_name" }
          embedding: { column: "embedding" }
      - type: "NODE"
        node: "order"
        table: "orders"
        properties:
          id: { column: "order_id" }
          placedAt: { column: "placed_at" }
      - type: "RELATIONSHIP"
        relationship: "placed"
        table: "orders"
        from_node:
          properties:
            id: { column: "customer_id" }
        to_node:
          properties:
            id: { column: "order_id" }
        properties:
          channel: { column: "channel" }
      - type: "QUERY"
        table: "order-events.csv"
        query: "MATCH (o) SET o.x = 1"
    incremental:
      - type: "NODE"
        node: "customer"
        table: "customers"
        properties:
          id: { column: "customer_id" }
"#;

    const OGS_JSON: &str = r#"{
      "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
      "version": "1",
      "id": "shop",
      "nodes": {
        "customer": {"properties": {
          "id": {"type": "STRING"},
          "name": {"type": "STRING"},
          "embedding": {"type": "VECTOR<FLOAT32>", "dimension": 3}
        }},
        "order": {"properties": {
          "id": {"type": "STRING"},
          "placedAt": {"type": "ZONED DATETIME"}
        }}
      },
      "relationships": {
        "placed": {
          "type": "PLACED",
          "from": {"node": "customer"},
          "to": {"node": "order"},
          "properties": {"channel": {"type": "STRING"}}
        }
      },
      "extensions": {
        "data_source_mappings": {
          "initial-load": [
            {"type": "NODE", "node": "customer", "table": "customers", "properties": {
              "id": {"column": "customer_id"},
              "name": {"column": "full_name"},
              "embedding": {"column": "embedding"}
            }},
            {"type": "NODE", "node": "order", "table": "orders", "properties": {
              "id": {"column": "order_id"},
              "placedAt": {"column": "placed_at"}
            }},
            {"type": "RELATIONSHIP", "relationship": "placed", "table": "orders",
             "from_node": {"properties": {"id": {"column": "customer_id"}}},
             "to_node": {"properties": {"id": {"column": "order_id"}}},
             "properties": {"channel": {"column": "channel"}}},
            {"type": "QUERY", "table": "order-events.csv", "query": "MATCH (o) SET o.x = 1"}
          ],
          "incremental": [
            {"type": "NODE", "node": "customer", "table": "customers", "properties": {
              "id": {"column": "customer_id"}
            }}
          ]
        }
      }
    }"#;

    const OGS_LIVE: &str = r#"{
      "tables": {
        "customers": {"columns": [
          {"name": "customer_id", "type": "VARCHAR"},
          {"name": "full_name", "type": "INTEGER"},
          {"name": "embedding", "type": "VECTOR"}
        ]},
        "orders": {"columns": [
          {"name": "order_id", "type": "VARCHAR"},
          {"name": "placed_at", "type": "TIMESTAMPTZ"},
          {"name": "customer_id", "type": "VARCHAR"},
          {"name": "channel", "type": "VARCHAR"}
        ]}
      }
    }"#;

    #[test]
    fn the_ontology_document_routes_by_shape_and_reads_its_mappings() {
        let definitions = load_yaml_definitions(OGS_YAML, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "neo4j-ontology-graph-spec");
        assert_eq!(definitions.models, 1);
        // Eight bindings stand; the query mapping binds none and
        // the incremental set's repeated binding dedupes.
        assert_eq!(definitions.references.len(), 8);
        let placed_at = definitions
            .references
            .iter()
            .find(|r| r.artifact == "order.property.placedAt")
            .unwrap();
        assert_eq!(placed_at.model, "shop");
        assert_eq!(placed_at.relation, "orders");
        assert_eq!(placed_at.column, "placed_at");
        assert_eq!(placed_at.declared_type.as_deref(), Some("datetimetz"));
        let embedding = definitions
            .references
            .iter()
            .find(|r| r.artifact == "customer.property.embedding")
            .unwrap();
        assert_eq!(embedding.declared_type.as_deref(), Some("vector"));
        let from = definitions
            .references
            .iter()
            .find(|r| r.artifact == "placed.from.id")
            .unwrap();
        assert_eq!(from.relation, "orders");
        assert_eq!(from.column, "customer_id");
        assert_eq!(from.declared_type.as_deref(), Some("string"));
    }

    #[test]
    fn the_ontology_json_form_yields_the_yaml_forms_references() {
        let yaml = load_ogs_yaml_model(OGS_YAML, "model.yaml", "d".to_string()).unwrap();
        let direct = load_ogs_json_model(OGS_JSON, "model.json", "d".to_string()).unwrap();
        assert_eq!(direct.format, "neo4j-ontology-graph-spec");
        assert_eq!(direct.references, yaml.references);
        let routed = load_json_definitions(OGS_JSON, "model.json", "d".to_string()).unwrap();
        assert_eq!(routed.format, "neo4j-ontology-graph-spec");
        assert_eq!(routed.references, yaml.references);
    }

    #[test]
    fn the_ontology_document_audits_against_the_live_schema() {
        let definitions = load_ogs_yaml_model(OGS_YAML, "model.yaml", "d".to_string()).unwrap();
        let live = load_live_schema(OGS_LIVE, "live.json", "l".to_string()).unwrap();
        let findings = StubDriftAuditor.audit(&definitions, &live);
        // The name column stands under an integer type against a
        // declared string. The zoned datetime folds to the
        // timestamp family and the vector spelling matches its
        // own, so neither is charged.
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].rule_id, "AW-DRF-03");
        assert_eq!(findings[0].artifact, "customer.property.name");
    }

    #[test]
    fn ontology_type_spellings_fold_to_the_family_kinds() {
        let json = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "kinds",
          "nodes": {"thing": {"properties": {
            "tags": {"type": "LIST<STRING>"},
            "score": {"type": "INTEGER32"},
            "ratio": {"type": "FLOAT32"},
            "born": {"type": "DATE"},
            "at": {"type": "LOCAL DATETIME"},
            "alarm": {"type": "LOCAL TIME"},
            "anything": {"type": "ANY"}
          }}},
          "extensions": {"data_source_mappings": {"m": [
            {"type": "NODE", "node": "thing", "table": "things", "properties": {
              "tags": {"column": "tags"},
              "score": {"column": "score"},
              "ratio": {"column": "ratio"},
              "born": {"column": "born"},
              "at": {"column": "at"},
              "alarm": {"column": "alarm"},
              "anything": {"column": "anything"}
            }}
          ]}}
        }"#;
        let definitions = load_ogs_json_model(json, "model.json", "d".to_string()).unwrap();
        let declared = |artifact: &str| {
            definitions
                .references
                .iter()
                .find(|r| r.artifact == artifact)
                .unwrap()
                .declared_type
                .as_deref()
        };
        assert_eq!(declared("thing.property.tags"), Some("string"));
        assert_eq!(declared("thing.property.score"), Some("integer"));
        assert_eq!(declared("thing.property.ratio"), Some("float"));
        assert_eq!(declared("thing.property.born"), Some("date"));
        assert_eq!(declared("thing.property.at"), Some("datetime"));
        assert_eq!(declared("thing.property.alarm"), Some("time"));
        assert_eq!(declared("thing.property.anything"), None);
    }

    #[test]
    fn ontology_edge_shapes_are_judged_as_written() {
        // An ontology with no mappings loads with no references. A
        // binding whose property the node does not declare still
        // forms its reference, carrying no type. A mappings value
        // that is not a map of sets is refused by name.
        let bare = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "bare",
          "nodes": {"thing": {"properties": {"id": {"type": "STRING"}}}}
        }"#;
        let definitions = load_ogs_json_model(bare, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.models, 1);
        assert_eq!(definitions.references.len(), 0);
        let undeclared = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "loose",
          "nodes": {"thing": {"properties": {"id": {"type": "STRING"}}}},
          "extensions": {"data_source_mappings": {"m": [
            {"type": "NODE", "node": "thing", "table": "things", "properties": {
              "nickname": {"column": "nick"}
            }}
          ]}}
        }"#;
        let definitions = load_ogs_json_model(undeclared, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(
            definitions.references[0].artifact,
            "thing.property.nickname"
        );
        assert_eq!(definitions.references[0].declared_type, None);
        let malformed = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "bad",
          "extensions": {"data_source_mappings": [1, 2]}
        }"#;
        assert!(load_ogs_json_model(malformed, "model.json", "d".to_string()).is_err());
    }

    #[test]
    fn ontology_routing_precedence_is_pinned_in_both_families() {
        // A datasets key wins over the ontology schema field in
        // JSON, as it wins over every later shape. In YAML the
        // vendor keys win over the schema field as well, the
        // ontology branch standing last; an ontology document
        // carries none of their root keys, while an annotated
        // export of theirs might carry a schema field.
        let json = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "name": "hybrid",
          "datasets": [
            {"name": "orders", "source": "sales.public.orders", "fields": [
              {"name": "amount", "expression": {"sql": "amount"}}
            ]}
          ]
        }"#;
        let definitions = load_json_definitions(json, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "ossie-semantic-model");
        let yaml = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
id: "hybrid"
nodes:
  thing:
    properties:
      id: { type: "STRING" }
tables:
  - name: other
"#;
        let definitions = load_yaml_definitions(yaml, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "snowflake-semantic-view");
    }

    #[test]
    fn a_deeply_nested_list_type_resolves_by_unwrapping() {
        let deep = format!("{}STRING{}", "LIST<".repeat(400), ">".repeat(400));
        let json = format!(
            r#"{{
              "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
              "id": "deep",
              "nodes": {{"thing": {{"properties": {{"tags": {{"type": "{deep}"}}}}}}}},
              "extensions": {{"data_source_mappings": {{"m": [
                {{"type": "NODE", "node": "thing", "table": "things", "properties": {{
                  "tags": {{"column": "tags"}}
                }}}}
              ]}}}}
            }}"#
        );
        let definitions = load_ogs_json_model(&json, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(
            definitions.references[0].declared_type.as_deref(),
            Some("string")
        );
    }

    #[test]
    fn deeply_nested_yaml_is_refused_rather_than_read() {
        let build = |levels: usize| {
            let mut text = String::from(
                "schema: \"https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json\"\nid: deep\nextensions:\n  custom:\n",
            );
            for level in 0..levels {
                text.push_str(&"  ".repeat(level + 2));
                text.push_str("k:\n");
            }
            text.push_str(&"  ".repeat(levels + 2));
            text.push_str("leaf\n");
            text
        };
        assert!(load_yaml_definitions(&build(40), "model.yaml", "d".to_string()).is_ok());
        assert!(load_yaml_definitions(&build(200), "model.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn a_prose_schema_annotation_does_not_capture_other_shapes() {
        let metric = r#"name: v
version: 1.1
schema: "curated ontology-graph-spec exports"
source: db.schema.orders
fields:
  - name: amount
    expr: amount
    type: decimal
"#;
        let definitions = load_yaml_definitions(metric, "view.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "databricks-metric-view");
        assert_eq!(definitions.references.len(), 1);
        let snowflake = r#"name: v
schema: "exported per ontology-graph-spec tooling"
tables:
  - name: t
    base_table:
      database: db
      schema: sch
      table: t
    dimensions:
      - name: amount
        expr: amount
        data_type: decimal
"#;
        let definitions = load_yaml_definitions(snowflake, "view.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "snowflake-semantic-view");
        let prose_only = "schema: \"about ontology-graph-spec in prose\"\nid: x\n";
        assert!(load_yaml_definitions(prose_only, "model.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn conflicting_duplicate_bindings_resolve_the_same_in_both_forms() {
        // The sets are written b before a in both forms; name
        // order walks a first, so its column stands in both. A
        // repeated set name keeps its last occurrence, as the
        // JSON parser keeps a repeated key.
        let json = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "dup",
          "nodes": {"thing": {"properties": {"id": {"type": "STRING"}}}},
          "extensions": {"data_source_mappings": {
            "b-set": [{"type": "NODE", "node": "thing", "table": "things", "properties": {"id": {"column": "col_from_b"}}}],
            "a-set": [{"type": "NODE", "node": "thing", "table": "things", "properties": {"id": {"column": "col_from_a"}}}]
          }}
        }"#;
        let from_json = load_ogs_json_model(json, "model.json", "d".to_string()).unwrap();
        assert_eq!(from_json.references.len(), 1);
        assert_eq!(from_json.references[0].column, "col_from_a");
        let yaml = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
id: "dup"
nodes:
  thing:
    properties:
      id: { type: "STRING" }
extensions:
  data_source_mappings:
    b-set:
      - type: "NODE"
        node: "thing"
        table: "things"
        properties:
          id: { column: "col_from_b" }
    a-set:
      - type: "NODE"
        node: "thing"
        table: "things"
        properties:
          id: { column: "col_from_a" }
"#;
        let from_yaml = load_ogs_yaml_model(yaml, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(from_yaml.references, from_json.references);
        let repeated = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
id: "dup"
nodes:
  thing:
    properties:
      id: { type: "STRING" }
extensions:
  data_source_mappings:
    m:
      - type: "NODE"
        node: "thing"
        table: "things"
        properties:
          id: { column: "first" }
    m:
      - type: "NODE"
        node: "thing"
        table: "things"
        properties:
          id: { column: "second" }
"#;
        let definitions = load_ogs_yaml_model(repeated, "model.yaml", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(definitions.references[0].column, "second");
    }

    #[test]
    fn mapping_shapes_the_loader_cannot_read_are_refused_by_name() {
        let wrap = |entry: &str| {
            format!(
                r#"{{
                  "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
                  "id": "bad",
                  "nodes": {{"thing": {{"properties": {{"id": {{"type": "STRING"}}}}}}}},
                  "extensions": {{"data_source_mappings": {{"m": [{entry}]}}}}
                }}"#
            )
        };
        let miscased = wrap(
            r#"{"type": "node", "node": "thing", "table": "things", "properties": {"id": {"column": "id"}}}"#,
        );
        assert!(load_ogs_json_model(&miscased, "model.json", "d".to_string()).is_err());
        let unknown = wrap(r#"{"type": "NODEE", "table": "things"}"#);
        assert!(load_ogs_json_model(&unknown, "model.json", "d".to_string()).is_err());
        let bare_entry = wrap(r#""just a string""#);
        assert!(load_ogs_json_model(&bare_entry, "model.json", "d".to_string()).is_err());
        let bare_binding = wrap(
            r#"{"type": "NODE", "node": "thing", "table": "things", "properties": {"id": "thing_id"}}"#,
        );
        assert!(load_ogs_json_model(&bare_binding, "model.json", "d".to_string()).is_err());
        let yaml_set_not_list = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
id: "bad"
extensions:
  data_source_mappings:
    m:
      type: "NODE"
"#;
        assert!(load_ogs_yaml_model(yaml_set_not_list, "model.yaml", "d".to_string()).is_err());
        let yaml_not_a_map = r#"schema: "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json"
id: "bad"
extensions:
  data_source_mappings: [1, 2]
"#;
        assert!(load_ogs_yaml_model(yaml_not_a_map, "model.yaml", "d".to_string()).is_err());
    }

    #[test]
    fn the_loader_never_consults_the_documents_version() {
        // The project's own movies example declares the 1.0.0
        // schema address; an arbitrary version label changes
        // nothing either. Routing and reading are by shape.
        let json = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.0.0/schema.json",
          "version": "banana",
          "id": "versioned",
          "nodes": {"thing": {"properties": {"id": {"type": "STRING"}}}},
          "extensions": {"data_source_mappings": {"m": [
            {"type": "NODE", "node": "thing", "table": "things", "properties": {"id": {"column": "thing_id"}}}
          ]}}
        }"#;
        let definitions = load_json_definitions(json, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.format, "neo4j-ontology-graph-spec");
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(definitions.references[0].model, "versioned");
    }

    #[test]
    fn an_undeclared_node_mapping_still_forms_its_references() {
        let json = r#"{
          "schema": "https://neo4j.com/docs/ontology-graph-spec/1.1.0/schema.json",
          "id": "loose",
          "extensions": {"data_source_mappings": {"m": [
            {"type": "NODE", "node": "ghost", "table": "ghosts", "properties": {"id": {"column": "ghost_id"}}}
          ]}}
        }"#;
        let definitions = load_ogs_json_model(json, "model.json", "d".to_string()).unwrap();
        assert_eq!(definitions.references.len(), 1);
        assert_eq!(definitions.references[0].artifact, "ghost.property.id");
        assert_eq!(definitions.references[0].declared_type, None);
    }
}
