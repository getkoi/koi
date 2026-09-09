//! Lint-only validation for Orihon's closed MDX profile.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path};

use markdown::mdast::{
    AttributeContent, AttributeValue, MdxJsxFlowElement, MdxJsxTextElement, Node,
};
use markdown::message::Place;
use markdown::{to_mdast, ParseOptions};
use thiserror::Error;

use crate::artifact::{ArtifactArchetype, ArtifactMetadata, BundlePaths};
use crate::catalog::{CatalogManifest, ComponentContract, PropContract, PropKind};
use crate::diagnostic::Diagnostic;

/// Validates source without compiling or evaluating MDX.
#[must_use]
pub fn validate_source(
    source: &str,
    path: &str,
    archetype: ArtifactArchetype,
    catalog: &CatalogManifest,
) -> Vec<Diagnostic> {
    let tree = match to_mdast(source, &ParseOptions::mdx()) {
        Ok(tree) => tree,
        Err(error) => {
            let (line, column) = error.place.as_deref().map_or((1, 1), |place| match place {
                Place::Position(position) => (position.start.line, position.start.column),
                Place::Point(point) => (point.line, point.column),
            });
            return vec![Diagnostic::new(
                path,
                line,
                column,
                "orihon/syntax",
                error.reason,
            )];
        }
    };

    let components = catalog
        .components
        .iter()
        .map(|component| (component.name.as_str(), component))
        .collect();
    let definitions = collect_definitions(&tree);
    let mut validator = Validator {
        path,
        components,
        seen_ids: HashSet::new(),
        component_counts: HashMap::new(),
        header_kind: None,
        definitions,
        diagnostics: Vec::new(),
    };
    validator.visit(&tree, None);

    if validator.diagnostics.is_empty() {
        validator.validate_archetype(archetype, catalog);
    }
    validator.diagnostics
}

/// Validates an artifact bundle or an `artifact.mdx` path against disk state.
///
/// # Errors
///
/// Returns [`CheckError`] when required bundle files cannot be read or decoded.
pub fn validate_path(
    target: &Path,
    catalog: &CatalogManifest,
) -> Result<Vec<Diagnostic>, CheckError> {
    let root = if target.is_dir() {
        target
    } else {
        target
            .parent()
            .ok_or_else(|| CheckError::NoBundleRoot(target.to_path_buf()))?
    };
    let paths = BundlePaths::new(root);
    let metadata_source = fs::read_to_string(&paths.metadata)?;
    let metadata: ArtifactMetadata = serde_json::from_str(&metadata_source)?;
    let source = fs::read_to_string(&paths.source)?;
    let source_path = paths.source.display().to_string();
    let mut diagnostics = validate_source(&source, &source_path, metadata.archetype, catalog);

    if metadata.format != "orihon.artifact/v1" {
        diagnostics.push(Diagnostic::new(
            paths.metadata.display().to_string(),
            1,
            1,
            "orihon/artifact-format",
            "artifact format must be `orihon.artifact/v1`",
        ));
    }
    if metadata.catalog_version != catalog.version {
        diagnostics.push(Diagnostic::new(
            paths.metadata.display().to_string(),
            1,
            1,
            "orihon/catalog-version",
            format!(
                "artifact catalog version {} does not match reader version {}",
                metadata.catalog_version, catalog.version
            ),
        ));
    }
    validate_asset_files(&source, &source_path, &paths, &mut diagnostics);
    Ok(diagnostics)
}

struct Validator<'a> {
    path: &'a str,
    components: HashMap<&'a str, &'a ComponentContract>,
    seen_ids: HashSet<String>,
    component_counts: HashMap<String, usize>,
    header_kind: Option<String>,
    definitions: HashMap<String, String>,
    diagnostics: Vec<Diagnostic>,
}

impl Validator<'_> {
    fn visit(&mut self, node: &Node, parent_component: Option<&str>) {
        match node {
            Node::MdxJsxFlowElement(element) => {
                self.visit_element(Element::Flow(element), parent_component);
                return;
            }
            Node::MdxJsxTextElement(element) => {
                self.visit_element(Element::Text(element), parent_component);
                return;
            }
            Node::MdxFlowExpression(_) | Node::MdxTextExpression(_) => {
                self.push(
                    node,
                    "orihon/no-expression",
                    "JavaScript expressions are not allowed",
                );
            }
            Node::MdxjsEsm(_) => {
                self.push(node, "orihon/no-esm", "imports and exports are not allowed");
            }
            Node::Html(_) => {
                self.push(node, "orihon/no-html", "raw HTML is not allowed");
            }
            Node::Image(image) => self.validate_asset(node, &image.url),
            Node::ImageReference(image) => {
                if let Some(url) = self.definitions.get(&image.identifier).cloned() {
                    self.validate_asset(node, &url);
                }
            }
            Node::Link(link) if !is_safe_link(&link.url) => {
                self.push(
                    node,
                    "orihon/safe-link",
                    "links may not use executable or local-file URL schemes",
                );
            }
            Node::LinkReference(link) => {
                if let Some(url) = self.definitions.get(&link.identifier) {
                    if !is_safe_link(url) {
                        self.push(
                            node,
                            "orihon/safe-link",
                            "links may not use executable or local-file URL schemes",
                        );
                    }
                }
            }
            Node::Text(text)
                if text.value.starts_with("import ") || text.value.starts_with("export ") =>
            {
                self.push(node, "orihon/no-esm", "imports and exports are not allowed");
            }
            _ => {}
        }

        if let Some(children) = node.children() {
            for child in children {
                self.visit(child, parent_component);
            }
        }
    }

    fn visit_element(&mut self, element: Element<'_>, parent_component: Option<&str>) {
        let Some(name) = element.name() else {
            self.push_element(
                element,
                "orihon/no-fragment",
                "JSX fragments are not allowed",
            );
            return;
        };

        if !name.starts_with(char::is_uppercase) {
            self.push_element(
                element,
                "orihon/no-html",
                "raw HTML elements are not allowed",
            );
            return;
        }

        let Some(contract) = self.components.get(name).copied() else {
            self.push_element(
                element,
                "orihon/known-component",
                format!("unknown Orihon component `{name}`"),
            );
            return;
        };

        *self.component_counts.entry(name.to_owned()).or_default() += 1;
        if let Some(parent) = parent_component {
            let valid_slot = self
                .components
                .get(parent)
                .is_some_and(|contract| contract.slots.iter().any(|slot| slot == name));
            if !valid_slot {
                self.push_element(
                    element,
                    "orihon/valid-slot",
                    format!("`{name}` is not allowed inside `{parent}`"),
                );
            }
        }

        self.validate_props(element, contract);
        for child in element.children() {
            self.visit(child, Some(name));
        }
    }

    fn validate_props(&mut self, element: Element<'_>, contract: &ComponentContract) {
        let mut present = HashSet::new();
        for attribute in element.attributes() {
            let AttributeContent::Property(attribute) = attribute else {
                self.push_element(
                    element,
                    "orihon/literal-prop",
                    "spread props are not allowed",
                );
                continue;
            };
            present.insert(attribute.name.as_str());
            if contract.name == "ArtifactHeader" && attribute.name == "readerGoal" {
                self.component_counts
                    .insert("ArtifactHeader.readerGoal".to_owned(), 1);
            }
            if contract.name == "ArtifactHeader" && attribute.name == "kind" {
                if let Some(AttributeValue::Literal(kind)) = &attribute.value {
                    self.header_kind = Some(kind.clone());
                }
            }

            if matches!(attribute.name.as_str(), "className" | "style") {
                self.push_element(
                    element,
                    "orihon/no-style",
                    "author-supplied className and style props are not allowed",
                );
                continue;
            }

            let Some(prop) = contract
                .props
                .iter()
                .find(|prop| prop.name == attribute.name)
            else {
                self.push_element(
                    element,
                    "orihon/known-prop",
                    format!("unknown prop `{}` on `{}`", attribute.name, contract.name),
                );
                continue;
            };

            if !prop_accepts(prop, attribute.value.as_ref()) {
                let rule = if matches!(attribute.value, Some(AttributeValue::Expression(_))) {
                    "orihon/literal-prop"
                } else {
                    "orihon/prop-value"
                };
                self.push_element(
                    element,
                    rule,
                    format!(
                        "prop `{}` on `{}` must be {}",
                        prop.name,
                        contract.name,
                        describe_prop(&prop.kind)
                    ),
                );
            }

            if attribute.name == "id" {
                if let Some(AttributeValue::Literal(id)) = &attribute.value {
                    if !self.seen_ids.insert(id.clone()) {
                        self.push_element(
                            element,
                            "orihon/unique-id",
                            format!("duplicate component id `{id}`"),
                        );
                    }
                }
            }
        }

        for prop in contract
            .props
            .iter()
            .filter(|prop| prop.required && !present.contains(prop.name.as_str()))
        {
            self.push_element(
                element,
                "orihon/required-prop",
                format!(
                    "component `{}` requires prop `{}`",
                    contract.name, prop.name
                ),
            );
        }
    }

    fn validate_asset(&mut self, node: &Node, url: &str) {
        let path = Path::new(url);
        let valid = url.starts_with("assets/")
            && !path.is_absolute()
            && path
                .components()
                .all(|component| matches!(component, Component::Normal(_)));
        if !valid {
            self.push(
                node,
                "orihon/local-asset",
                "embedded images must use a bundle-local `assets/` path",
            );
        }
    }

    fn validate_archetype(&mut self, archetype: ArtifactArchetype, catalog: &CatalogManifest) {
        let name = archetype_name(archetype);
        if self.header_kind.as_deref() != Some(name) {
            self.diagnostics.push(Diagnostic::new(
                self.path,
                1,
                1,
                "orihon/archetype",
                format!("ArtifactHeader.kind must match artifact archetype `{name}`"),
            ));
        }
        let Some(contract) = catalog
            .archetypes
            .iter()
            .find(|contract| contract.name == name)
        else {
            self.diagnostics.push(Diagnostic::new(
                self.path,
                1,
                1,
                "orihon/archetype",
                format!("catalog has no archetype contract for `{name}`"),
            ));
            return;
        };

        let missing = contract
            .required_components
            .iter()
            .filter(|component| !self.component_counts.contains_key(component.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        if !missing.is_empty() {
            self.diagnostics.push(Diagnostic::new(
                self.path,
                1,
                1,
                "orihon/archetype",
                format!(
                    "archetype `{name}` requires {}",
                    missing
                        .iter()
                        .map(|component| format!("`{component}`"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }

        if contract.reader_goal_required && !self.header_has_reader_goal() {
            self.diagnostics.push(Diagnostic::new(
                self.path,
                1,
                1,
                "orihon/archetype",
                "freeform artifacts require ArtifactHeader.readerGoal",
            ));
        }
    }

    fn header_has_reader_goal(&self) -> bool {
        // Prop-level validation runs before archetype validation. Presence is tracked
        // through a synthetic count written when the prop is encountered.
        self.component_counts
            .contains_key("ArtifactHeader.readerGoal")
    }

    fn push(&mut self, node: &Node, rule: &str, message: impl Into<String>) {
        let (line, column) = node.position().map_or((1, 1), |position| {
            (position.start.line, position.start.column)
        });
        self.diagnostics
            .push(Diagnostic::new(self.path, line, column, rule, message));
    }

    fn push_element(&mut self, element: Element<'_>, rule: &str, message: impl Into<String>) {
        let (line, column) = element.position().map_or((1, 1), |position| {
            (position.start.line, position.start.column)
        });
        self.diagnostics
            .push(Diagnostic::new(self.path, line, column, rule, message));
    }
}

#[derive(Clone, Copy)]
enum Element<'a> {
    Flow(&'a MdxJsxFlowElement),
    Text(&'a MdxJsxTextElement),
}

impl<'a> Element<'a> {
    fn name(self) -> Option<&'a str> {
        match self {
            Self::Flow(element) => element.name.as_deref(),
            Self::Text(element) => element.name.as_deref(),
        }
    }

    fn attributes(self) -> &'a [AttributeContent] {
        match self {
            Self::Flow(element) => &element.attributes,
            Self::Text(element) => &element.attributes,
        }
    }

    fn children(self) -> &'a [Node] {
        match self {
            Self::Flow(element) => &element.children,
            Self::Text(element) => &element.children,
        }
    }

    fn position(self) -> Option<&'a markdown::unist::Position> {
        match self {
            Self::Flow(element) => element.position.as_ref(),
            Self::Text(element) => element.position.as_ref(),
        }
    }
}

fn prop_accepts(prop: &PropContract, value: Option<&AttributeValue>) -> bool {
    match (&prop.kind, value) {
        (PropKind::Boolean, None) => true,
        (PropKind::String, Some(AttributeValue::Literal(_))) => true,
        (PropKind::Enum { values }, Some(AttributeValue::Literal(value))) => values.contains(value),
        (PropKind::Number, Some(AttributeValue::Expression(value))) => {
            value.value.parse::<f64>().is_ok_and(f64::is_finite)
        }
        (PropKind::Boolean, Some(AttributeValue::Expression(value))) => {
            matches!(value.value.as_str(), "true" | "false")
        }
        _ => false,
    }
}

fn describe_prop(kind: &PropKind) -> String {
    match kind {
        PropKind::String => "a literal string".to_owned(),
        PropKind::Number => "a literal finite number".to_owned(),
        PropKind::Boolean => "a literal boolean".to_owned(),
        PropKind::Enum { values } => values
            .iter()
            .map(|value| format!("`{value}`"))
            .collect::<Vec<_>>()
            .join(" or "),
    }
}

fn archetype_name(archetype: ArtifactArchetype) -> &'static str {
    match archetype {
        ArtifactArchetype::Proposal => "proposal",
        ArtifactArchetype::QuestionDeepDive => "question-deep-dive",
        ArtifactArchetype::PlanReview => "plan-review",
        ArtifactArchetype::PrWalkthrough => "pr-walkthrough",
        ArtifactArchetype::ResearchBrief => "research-brief",
        ArtifactArchetype::Freeform => "freeform",
    }
}

fn validate_asset_files(
    source: &str,
    source_path: &str,
    paths: &BundlePaths,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Ok(tree) = to_mdast(source, &ParseOptions::mdx()) else {
        return;
    };
    let assets_root = paths.assets.canonicalize().ok();
    let definitions = collect_definitions(&tree);
    visit_images(&tree, &definitions, &mut |node, url| {
        if !is_local_asset_path(url) {
            return;
        }
        let candidate = paths.root.join(url);
        let contained = assets_root.as_ref().is_some_and(|root| {
            candidate
                .canonicalize()
                .is_ok_and(|canonical| canonical.starts_with(root))
        });
        if !contained {
            let (line, column) = node.position().map_or((1, 1), |position| {
                (position.start.line, position.start.column)
            });
            diagnostics.push(Diagnostic::new(
                source_path,
                line,
                column,
                "orihon/local-asset",
                format!("asset `{url}` is missing or resolves outside the bundle assets directory"),
            ));
        }
    });
}

fn visit_images(
    node: &Node,
    definitions: &HashMap<String, String>,
    visitor: &mut impl FnMut(&Node, &str),
) {
    match node {
        Node::Image(image) => visitor(node, &image.url),
        Node::ImageReference(image) => {
            if let Some(url) = definitions.get(&image.identifier) {
                visitor(node, url);
            }
        }
        _ => {}
    }
    if let Some(children) = node.children() {
        for child in children {
            visit_images(child, definitions, visitor);
        }
    }
}

fn collect_definitions(root: &Node) -> HashMap<String, String> {
    let mut definitions = HashMap::new();
    fn visit(node: &Node, definitions: &mut HashMap<String, String>) {
        if let Node::Definition(definition) = node {
            definitions.insert(definition.identifier.clone(), definition.url.clone());
        }
        if let Some(children) = node.children() {
            for child in children {
                visit(child, definitions);
            }
        }
    }
    visit(root, &mut definitions);
    definitions
}

fn is_local_asset_path(url: &str) -> bool {
    let path = Path::new(url);
    url.starts_with("assets/")
        && !path.is_absolute()
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

fn is_safe_link(url: &str) -> bool {
    let normalized = url.trim().to_ascii_lowercase();
    !["javascript:", "data:", "vbscript:", "file:"]
        .iter()
        .any(|scheme| normalized.starts_with(scheme))
}

/// A bundle could not be loaded for preflight.
#[derive(Debug, Error)]
pub enum CheckError {
    /// A required bundle file could not be read.
    #[error("failed to read artifact bundle: {0}")]
    Io(#[from] std::io::Error),
    /// `artifact.json` does not match the identity contract.
    #[error("artifact metadata is invalid: {0}")]
    Metadata(#[from] serde_json::Error),
    /// A file target has no parent bundle directory.
    #[error("artifact source has no bundle directory: {}", .0.display())]
    NoBundleRoot(std::path::PathBuf),
}
