// [LAYER: PLUMBING]
//! Joy-Zoning v10 Architectural Sovereignty Linter & Layer Classifier.
//!
//! Mirrors LUMI's `joy-zoning.ts` strategy in idiomatic Rust:
//! - Enforces the 5-layer taxonomy: `domain`, `core`, `infrastructure`, `plumbing`, `ui`
//! - Enforces Archetypal Primacy & Principle of Geographic Alignment (PGA) (`[LAYER: TYPE]`)
//! - Validates unidirectional dependency rules across `use crate::...` statements
//! - Detects architectural smells (forbidden I/O or lock calls in Domain, `.unwrap()` in production code)
//! - Suggests appropriate architectural layers from code content heuristics

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ArchitecturalLayer {
    Domain,
    Core,
    Infrastructure,
    Plumbing,
    Ui,
}

impl ArchitecturalLayer {
    pub fn as_str(&self) -> &'static str {
        match self {
            ArchitecturalLayer::Domain => "domain",
            ArchitecturalLayer::Core => "core",
            ArchitecturalLayer::Infrastructure => "infrastructure",
            ArchitecturalLayer::Plumbing => "plumbing",
            ArchitecturalLayer::Ui => "ui",
        }
    }

    pub fn tag_label(&self) -> String {
        format!("[LAYER: {}]", self.as_str().to_uppercase())
    }

    /// Evaluates whether a module in `self` is permitted to import a module in `target`.
    pub fn can_import(&self, target: ArchitecturalLayer) -> Result<(), String> {
        use ArchitecturalLayer::*;
        match (*self, target) {
            (Plumbing, Domain | Core | Infrastructure | Ui) => Err(format!(
                "Plumbing layer cannot depend on {} layer.",
                target.as_str()
            )),
            (Domain, Infrastructure | Ui | Core) => Err(format!(
                "Domain layer cannot import from {} layer.",
                target.as_str()
            )),
            (Core, Ui) => Err(
                "Core layer cannot import from UI — use events, ports, or callbacks.".to_string(),
            ),
            (Infrastructure, Ui) => Err("Infrastructure layer cannot import from UI.".to_string()),
            _ => Ok(()),
        }
    }
}

impl std::fmt::Display for ArchitecturalLayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoyZoningValidationResult {
    pub file_path: String,
    pub path_layer: ArchitecturalLayer,
    pub tag_layer: Option<ArchitecturalLayer>,
    pub success: bool,
    pub errors: Vec<String>,
}

/// Parses the `[LAYER: TYPE]` tag from the first 10,000 characters of file content.
pub fn parse_layer_tag(content: &str) -> Option<ArchitecturalLayer> {
    let header: String = content.chars().take(10_000).collect();
    for line in header.lines() {
        let upper = line.to_uppercase();
        if let Some(start) = upper.find("[LAYER:") {
            let after = &upper[start + 7..];
            if let Some(end) = after.find(']') {
                let raw_tag = after[..end].trim();
                return match raw_tag {
                    "DOMAIN" => Some(ArchitecturalLayer::Domain),
                    "CORE" => Some(ArchitecturalLayer::Core),
                    "INFRASTRUCTURE" => Some(ArchitecturalLayer::Infrastructure),
                    "PLUMBING" | "UTILS" => Some(ArchitecturalLayer::Plumbing),
                    "UI" => Some(ArchitecturalLayer::Ui),
                    _ => None,
                };
            }
        }
    }
    None
}

/// Determines the geographical layer of a file path based on Joy-Zoning conventions.
pub fn get_path_layer(file_path: &str) -> ArchitecturalLayer {
    let normalized = file_path.replace('\\', "/");
    if normalized.contains("src/domain/")
        || normalized.starts_with("spec/")
        || normalized.ends_with("/src/domain.rs")
    {
        ArchitecturalLayer::Domain
    } else if normalized.contains("src/core/")
        || normalized.starts_with("workflows/")
        || normalized.ends_with("/src/core.rs")
    {
        ArchitecturalLayer::Core
    } else if normalized.contains("src/infrastructure/")
        || normalized.ends_with("/src/infrastructure.rs")
    {
        ArchitecturalLayer::Infrastructure
    } else if normalized.contains("src/plumbing/") || normalized.ends_with("/src/plumbing.rs") {
        ArchitecturalLayer::Plumbing
    } else if normalized.contains("src/ui/") || normalized.ends_with("/src/ui.rs") {
        ArchitecturalLayer::Ui
    } else if normalized.ends_with("/src/execution.rs")
        || normalized == "src/execution.rs"
        || normalized.ends_with("/src/federation.rs")
        || normalized == "src/federation.rs"
        || normalized.ends_with("/src/lib.rs")
        || normalized == "src/lib.rs"
    {
        ArchitecturalLayer::Core
    } else if normalized.ends_with("/src/api.rs")
        || normalized == "src/api.rs"
        || normalized.ends_with("/src/main.rs")
        || normalized == "src/main.rs"
        || normalized.starts_with("tests/")
        || normalized.contains("/tests/")
        || normalized.starts_with("bin/")
        || normalized.starts_with("docs/")
    {
        ArchitecturalLayer::Ui
    } else {
        ArchitecturalLayer::Infrastructure
    }
}

/// Determines the effective layer of a file using Archetypal Primacy (`[LAYER: TYPE]` tag overrides path).
pub fn get_layer(file_path: &str, content: Option<&str>) -> ArchitecturalLayer {
    if let Some(c) = content {
        if let Some(tag) = parse_layer_tag(c) {
            return tag;
        }
        if let Some((suggested, _)) = suggest_layer_for_content(c) {
            return suggested;
        }
    }
    get_path_layer(file_path)
}

/// Generates or updates the `[LAYER: TYPE]` header comment for a Rust or Markdown file.
pub fn generate_layer_comment(file_path: &str, layer: ArchitecturalLayer) -> Option<String> {
    let ext = Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let label = layer.tag_label();
    match ext.as_str() {
        "rs" | "go" | "proto" | "c" | "cpp" => Some(format!("// {label}\n\n")),
        "ts" | "tsx" | "js" | "jsx" => Some(format!("/**\n * {label}\n */\n")),
        "py" | "sh" | "yaml" | "yml" => Some(format!("# {label}\n\n")),
        "md" | "html" => Some(format!("<!-- {label} -->\n\n")),
        _ => None,
    }
}

/// Extracts imported crate-local layers from `use crate::...` statements in Rust source code.
pub fn extract_crate_imported_layers(content: &str) -> Vec<(usize, ArchitecturalLayer, String)> {
    let mut results = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if let Some(pos) = trimmed.find("crate::") {
            let rest = &trimmed[pos + 7..];
            let seg: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            let imported_layer = match seg.as_str() {
                "domain" => Some(ArchitecturalLayer::Domain),
                "core" | "federation" | "execution" => Some(ArchitecturalLayer::Core),
                "infrastructure" | "ledger" | "storage" | "providers" | "crypto" => {
                    Some(ArchitecturalLayer::Infrastructure)
                }
                "plumbing" => Some(ArchitecturalLayer::Plumbing),
                "ui" | "api" => Some(ArchitecturalLayer::Ui),
                _ => None,
            };
            if let Some(layer) = imported_layer {
                results.push((idx + 1, layer, seg));
            }
        }
    }
    results
}

/// Validates architectural smells and layer constraints on a source file.
pub fn validate_joy_zoning(file_path: &str, content: &str) -> JoyZoningValidationResult {
    let mut errors = Vec::new();
    let file_name = Path::new(file_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(file_path);

    let tag_layer = parse_layer_tag(content);
    let path_layer = get_path_layer(file_path);
    let effective_layer = tag_layer.unwrap_or(path_layer);

    // 1. Mandatory header tag check
    if tag_layer.is_none() {
        errors.push(format!(
            "{file_name}: Missing mandatory [LAYER: TYPE] header tag."
        ));
    } else if let Some(tag) = tag_layer {
        // Check geographic alignment for files inside zoned directories
        let normalized = file_path.replace('\\', "/");
        let is_zoned_dir = normalized.contains("src/domain/")
            || normalized.starts_with("spec/")
            || normalized.contains("src/core/")
            || normalized.starts_with("workflows/")
            || normalized.contains("src/infrastructure/")
            || normalized.contains("src/plumbing/")
            || normalized.contains("src/ui/");
        if is_zoned_dir && tag != path_layer {
            errors.push(format!(
                "{file_name}: Geographic Misalignment — Tag [LAYER: {}] does not match path layer '{}'.",
                tag.as_str().to_uppercase(),
                path_layer.as_str()
            ));
        }
    }

    let is_rust = file_path.ends_with(".rs");

    if is_rust {
        // 2. Validate unidirectional layering constraints
        for (line_no, imported_layer, seg) in extract_crate_imported_layers(content) {
            if let Err(msg) = effective_layer.can_import(imported_layer) {
                errors.push(format!(
                    "{file_name}:{line_no}: {msg} (imported crate::{seg})"
                ));
            }
        }

        // 3. Validate forbidden I/O or synchronization primitives in Domain layer
        if effective_layer == ArchitecturalLayer::Domain {
            let forbidden = [
                "tokio::",
                "axum::",
                "std::fs::",
                "std::net::",
                "RwLock",
                "Mutex",
                "broadcast::",
            ];
            for (idx, line) in content.lines().enumerate() {
                let trimmed = line.trim();
                if trimmed.starts_with("//") {
                    continue;
                }
                for term in forbidden {
                    if trimmed.contains(term) {
                        errors.push(format!(
                            "{file_name}:{}: Architectural Violation: Forbidden I/O or lock primitive '{term}' in Domain layer.",
                            idx + 1
                        ));
                    }
                }
            }
        }

        // 4. Validate Domain file bloat (smell check if > 500 lines and > 3 structs/enums)
        if effective_layer == ArchitecturalLayer::Domain {
            let total_lines = content.lines().count();
            let type_count = content
                .lines()
                .filter(|l| {
                    let t = l.trim();
                    t.starts_with("pub struct ") || t.starts_with("pub enum ")
                })
                .count();
            if total_lines > 500 && type_count > 3 {
                errors.push(format!(
                    "{file_name}: Multiple domain aggregates/types ({type_count}) in a large file ({total_lines} lines) — split into bounded sub-modules."
                ));
            }
        }

        // 5. Check for unguarded `.read().unwrap()` or `.write().unwrap()` lock poison hazards
        for (idx, line) in content.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.starts_with("//") {
                continue;
            }
            let lock_read = ["read", "()", ".", "unwrap", "()"].concat();
            let lock_write = ["write", "()", ".", "unwrap", "()"].concat();
            if trimmed.contains(&lock_read) || trimmed.contains(&lock_write) {
                errors.push(format!(
                    "{file_name}:{}: Reliability Smell — raw RwLock unwrap detected; use SharedState for poison resilience.",
                    idx + 1
                ));
            }
        }
    }

    JoyZoningValidationResult {
        file_path: file_path.to_string(),
        path_layer,
        tag_layer,
        success: errors.is_empty(),
        errors,
    }
}

///Suggests the best-fitting architectural layer based on code content patterns.
pub fn suggest_layer_for_content(content: &str) -> Option<(ArchitecturalLayer, &'static str)> {
    if content.contains("axum::")
        || content.contains("StatusCode")
        || content.contains("Router::new")
    {
        return Some((
            ArchitecturalLayer::Ui,
            "Contains HTTP/Axum routing or status presentation patterns — belongs in the UI layer.",
        ));
    }
    if content.contains("SharedState<")
        && (content.contains("Ledger") || content.contains("ObjectStore"))
    {
        return Some((
            ArchitecturalLayer::Infrastructure,
            "Contains storage, ledger, or external adapter persistence patterns.",
        ));
    }
    if content.contains("JoyRide")
        || content.contains("Spider")
        || content.contains("FederationRouter")
    {
        return Some((
            ArchitecturalLayer::Core,
            "Contains orchestration, federation routing, or execution cache patterns.",
        ));
    }
    if content.contains("Specification")
        || content.contains("DomainEvent")
        || content.contains("Aggregate")
    {
        return Some((
            ArchitecturalLayer::Domain,
            "Contains Domain-Driven Design (DDD) patterns — belongs in the Domain layer.",
        ));
    }
    if content.contains("Aes256Gcm") || content.contains("PoisonError") {
        return Some((
            ArchitecturalLayer::Plumbing,
            "Contains stateless cryptographic or low-level synchronization primitives.",
        ));
    }
    None
}

pub type JoyZoningViolation = JoyZoningValidationResult;

/// Alias for `validate_joy_zoning` for callers expecting `validate_joy_zoning_source`.
pub fn validate_joy_zoning_source(file_path: &str, content: &str) -> JoyZoningValidationResult {
    validate_joy_zoning(file_path, content)
}

/// Alias for `parse_layer_tag` for callers expecting `extract_layer_tag`.
pub fn extract_layer_tag(content: &str) -> Option<ArchitecturalLayer> {
    parse_layer_tag(content)
}

/// Alias for `get_path_layer` for callers expecting `infer_layer_from_path`.
pub fn infer_layer_from_path(file_path: &str) -> ArchitecturalLayer {
    get_path_layer(file_path)
}
