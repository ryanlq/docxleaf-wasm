use std::collections::HashMap;
use std::collections::HashSet;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;
use crate::model::ImageTarget;
use crate::xml;
use crate::xml::Element;
use crate::xml::Ns;
use crate::xml::Tree;
use crate::xml::TreeBudget;
use crate::zip::Archive;

const PACKAGE_RELATIONSHIPS: &str = "_rels/.rels";
const CONTENT_TYPES: &str = "[Content_Types].xml";

const ALT_CHUNK: &str = "aFChunk";
const CORE_PROPERTIES: &str = "core-properties";
const EXTENDED_PROPERTIES: &str = "extended-properties";
const CUSTOM_XML: &str = "customXml";
const CUSTOM_XML_PROPERTIES: &str = "customXmlProps";
const CORE_PROPERTIES_STORE: &str = "{6C3C8BC8-F283-45AE-878A-BAB7291924A1}";
const EXTENDED_PROPERTIES_STORE: &str = "{6668398D-A668-4E3E-A5EB-62B293D839F1}";

#[derive(Debug)]
pub(crate) struct Package<'a> {
    archive: Archive<'a>,
    limits: Limits,
    budget: TreeBudget,
    main_part: String,
    relationships: Vec<Relationship>,
    root_relationships: Vec<Relationship>,
    content_types: Option<ContentTypes>,
    damaged: HashSet<(String, Rule)>,
}

#[derive(Debug, Default)]
struct ContentTypes {
    defaults: HashMap<String, String>,
    overrides: HashMap<String, String>,
}

#[derive(Debug)]
pub(crate) struct Part {
    tree: Tree,
    folder: String,
    relationships: Vec<Relationship>,
    by_id: HashMap<String, usize>,
}

#[cfg(test)]
thread_local! {
    pub(crate) static RELATIONSHIP_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Debug)]
struct Relationship {
    id: String,
    kind: String,
    target: String,
    external: bool,
}

impl<'a> Package<'a> {
    pub(crate) fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, Error> {
        Self::from_archive(Archive::open(bytes, limits)?, limits)
    }

    pub(crate) fn from_parts(
        parts: Vec<(String, Vec<u8>)>,
        limits: &Limits,
    ) -> Result<Self, Error> {
        Self::from_archive(Archive::loose(parts, limits), limits)
    }

    fn from_archive(mut archive: Archive<'a>, limits: &Limits) -> Result<Self, Error> {
        let mut budget = TreeBudget::new(limits);
        let root_rels = archive
            .read(PACKAGE_RELATIONSHIPS)?
            .ok_or_else(|| missing(format!("the package has no {PACKAGE_RELATIONSHIPS} part")))?;
        let root_relationships =
            relationships_of(lenient(&root_rels, RELATIONSHIPS, limits, &mut budget)?);
        let main_target = root_relationships
            .iter()
            .rev()
            .find(|relationship| !relationship.external && relationship.is("officeDocument"))
            .ok_or_else(|| missing("the package has no officeDocument relationship"))?;
        let main_part = resolve("", &main_target.target);
        let relationships = match archive.read(&relationships_part(&main_part))? {
            Some(rels) => relationships_of(lenient(&rels, RELATIONSHIPS, limits, &mut budget)?),
            None => Vec::new(),
        };
        Ok(Self {
            archive,
            limits: limits.clone(),
            budget,
            main_part,
            relationships,
            root_relationships,
            content_types: None,
            damaged: HashSet::new(),
        })
    }

    pub(crate) fn main_document(&mut self) -> Result<Part, Error> {
        let bytes = self
            .archive
            .read(&self.main_part)?
            .ok_or_else(|| missing(format!("the package has no {} part", self.main_part)))?;
        let tree = xml::parse_main(&bytes, &self.limits, &mut self.budget)?;
        Ok(Part::new(
            tree,
            directory(&self.main_part),
            self.relationships.clone(),
        ))
    }

    pub(crate) fn related_part(&mut self, kind: PartKind) -> Result<Option<Part>, Error> {
        let Some(relationship) = self
            .relationships
            .iter()
            .find(|relationship| !relationship.external && relationship.is(kind.suffix()))
        else {
            return Ok(None);
        };
        let name = resolve(directory(&self.main_part), &relationship.target);
        self.load(&name, kind)
    }

    pub(crate) fn has_part(&self, name: &str) -> bool {
        self.archive.contains(name)
    }

    pub(crate) fn data_store_parts(&mut self) -> Vec<(Option<&'static str>, String)> {
        let mut parts = Vec::new();
        for relationship in self
            .root_relationships
            .iter()
            .filter(|relationship| !relationship.external)
        {
            let id = if relationship.is(CORE_PROPERTIES) {
                Some(CORE_PROPERTIES_STORE)
            } else if relationship.is(EXTENDED_PROPERTIES) {
                Some(EXTENDED_PROPERTIES_STORE)
            } else if relationship.is(CUSTOM_XML) {
                None
            } else {
                continue;
            };
            parts.push((id, resolve("", &relationship.target)));
        }
        let folder = directory(&self.main_part).to_string();
        for relationship in self
            .relationships
            .iter()
            .filter(|relationship| !relationship.external && relationship.is(CUSTOM_XML))
        {
            parts.push((None, resolve(&folder, &relationship.target)));
        }
        parts
    }

    pub(crate) fn data_store_properties(&mut self, item: &str) -> Option<String> {
        let relationships = relationships_of(
            self.read_lenient(&relationships_part(item), RELATIONSHIPS)
                .ok()?,
        );
        let properties = relationships.iter().find(|relationship| {
            !relationship.external && relationship.is(CUSTOM_XML_PROPERTIES)
        })?;
        Some(resolve(directory(item), &properties.target))
    }

    pub(crate) fn limits(&self) -> &Limits {
        &self.limits
    }

    pub(crate) fn bytes_read(&self) -> u64 {
        self.archive.produced()
    }

    pub(crate) fn budget(&mut self) -> &mut TreeBudget {
        &mut self.budget
    }

    pub(crate) fn nested_limits(&self) -> Limits {
        Limits {
            max_total_bytes: self
                .limits
                .max_total_bytes
                .saturating_sub(self.archive.produced()),
            max_tree_bytes: self.budget.remaining(),
            ..self.limits.clone()
        }
    }

    pub(crate) fn absorb(&mut self, nested: &Package<'_>) -> Result<(), Error> {
        self.archive.add_produced(nested.archive.produced());
        let used = nested
            .limits
            .max_tree_bytes
            .saturating_sub(nested.budget.remaining());
        self.budget
            .charge(usize::try_from(used).unwrap_or(usize::MAX))
    }

    pub(crate) fn part_bytes(&mut self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        self.archive.read(name)
    }

    pub(crate) fn content_type(&mut self, name: &str) -> Result<Option<String>, Error> {
        if self.content_types.is_none() {
            let tree = self.read_lenient(CONTENT_TYPES, CONTENT_TYPES_RULE)?;
            self.content_types = Some(content_types_of(tree));
        }
        let Some(types) = &self.content_types else {
            return Ok(None);
        };
        let wanted = name.trim_start_matches('/').to_ascii_lowercase();
        if let Some(declared) = types.overrides.get(&wanted) {
            return Ok(Some(declared.clone()));
        }
        Ok(wanted
            .rsplit_once('.')
            .and_then(|(_, extension)| types.defaults.get(extension))
            .cloned())
    }

    pub(crate) fn part_named(&mut self, name: &str, kind: PartKind) -> Result<Option<Part>, Error> {
        self.load(name, kind)
    }

    fn read_lenient(&mut self, name: &str, rule: Rule) -> Result<Option<Tree>, Error> {
        let key = (name.to_string(), rule);
        if self.damaged.contains(&key) {
            return Ok(None);
        }
        let Some(bytes) = self.archive.read(name)? else {
            return Ok(None);
        };
        let tree = lenient(&bytes, rule, &self.limits, &mut self.budget)?;
        if tree.is_none() {
            self.damaged.insert(key);
        }
        Ok(tree)
    }

    fn load(&mut self, name: &str, kind: PartKind) -> Result<Option<Part>, Error> {
        let Some(tree) = self.read_lenient(name, kind.rule())? else {
            return Ok(None);
        };
        let relationships =
            relationships_of(self.read_lenient(&relationships_part(name), RELATIONSHIPS)?);
        Ok(Some(Part::new(tree, directory(name), relationships)))
    }
}

impl Part {
    pub(crate) fn has_name(&self, name: &str) -> bool {
        self.tree.has_name(name)
    }

    pub(crate) fn root(&self) -> Element<'_> {
        self.tree.root()
    }

    pub(crate) fn top_level(&self) -> impl Iterator<Item = Element<'_>> {
        self.tree.top_level()
    }

    fn new(tree: Tree, folder: &str, relationships: Vec<Relationship>) -> Self {
        let mut by_id = HashMap::with_capacity(relationships.len());
        for (index, relationship) in relationships.iter().enumerate() {
            by_id.entry(relationship.id.clone()).or_insert(index);
        }
        Self {
            tree,
            folder: folder.to_string(),
            relationships,
            by_id,
        }
    }

    fn relationship(&self, id: &str, suffix: &str) -> Option<&Relationship> {
        #[cfg(test)]
        RELATIONSHIP_LOOKUPS.with(|lookups| lookups.set(lookups.get().saturating_add(1)));
        self.by_id
            .get(id)
            .and_then(|index| self.relationships.get(*index))
            .filter(|relationship| relationship.is(suffix))
    }

    pub(crate) fn part_name(&self, id: &str, kind: PartKind) -> Option<String> {
        let relationship = self
            .relationship(id, kind.suffix())
            .filter(|relationship| !relationship.external)?;
        Some(resolve(&self.folder, &relationship.target))
    }

    pub(crate) fn alt_chunks(&self) -> Vec<(String, String)> {
        self.relationships
            .iter()
            .filter(|relationship| !relationship.external && relationship.is(ALT_CHUNK))
            .map(|relationship| {
                (
                    relationship.id.clone(),
                    resolve(&self.folder, &relationship.target),
                )
            })
            .collect()
    }

    pub(crate) fn related_part_names(&self, kind: PartKind) -> Vec<String> {
        self.relationships
            .iter()
            .filter(|relationship| !relationship.external && relationship.is(kind.suffix()))
            .map(|relationship| resolve(&self.folder, &relationship.target))
            .collect()
    }

    pub(crate) fn embedding(&self, id: &str) -> Option<String> {
        let relationship = self
            .relationship(id, "oleObject")
            .filter(|relationship| !relationship.external)?;
        Some(resolve(&self.folder, &relationship.target))
    }

    pub(crate) fn hyperlink(&self, id: &str) -> Option<&str> {
        self.relationship(id, "hyperlink")
            .map(|relationship| relationship.target.as_str())
    }

    pub(crate) fn image(&self, id: &str) -> Option<ImageTarget> {
        let relationship = self.relationship(id, "image")?;
        Some(if relationship.external {
            ImageTarget::External(relationship.target.clone())
        } else {
            ImageTarget::Part(resolve(&self.folder, &relationship.target))
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PartKind {
    Styles,
    Numbering,
    Footnotes,
    Endnotes,
    Comments,
    CommentsExtended,
    Settings,
    Header,
    Footer,
    DiagramData,
    Chart,
    Theme,
}

impl PartKind {
    fn root(self) -> (Ns, &'static str) {
        match self {
            Self::Styles => (Ns::W, "styles"),
            Self::Numbering => (Ns::W, "numbering"),
            Self::Footnotes => (Ns::W, "footnotes"),
            Self::Endnotes => (Ns::W, "endnotes"),
            Self::Comments => (Ns::W, "comments"),
            Self::CommentsExtended => (Ns::W15, "commentsEx"),
            Self::Settings => (Ns::W, "settings"),
            Self::Header => (Ns::W, "hdr"),
            Self::Footer => (Ns::W, "ftr"),
            Self::DiagramData => (Ns::Diagram, "dataModel"),
            Self::Chart => (Ns::Chart, "chartSpace"),
            Self::Theme => (Ns::A, "theme"),
        }
    }

    fn rule(self) -> Rule {
        let (ns, name) = self.root();
        Rule {
            root: Root::Named(ns, name),
            keeps_prefix: matches!(self, Self::Styles),
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Styles => "styles",
            Self::Numbering => "numbering",
            Self::Footnotes => "footnotes",
            Self::Endnotes => "endnotes",
            Self::Comments => "comments",
            Self::CommentsExtended => "commentsExtended",
            Self::Settings => "settings",
            Self::Header => "header",
            Self::Footer => "footer",
            Self::DiagramData => "diagramData",
            Self::Chart => "chart",
            Self::Theme => "theme",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Root {
    Any,
    Local(&'static str),
    Named(Ns, &'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Rule {
    root: Root,
    keeps_prefix: bool,
}

const RELATIONSHIPS: Rule = Rule {
    root: Root::Local("Relationships"),
    keeps_prefix: true,
};

const CONTENT_TYPES_RULE: Rule = Rule {
    root: Root::Any,
    keeps_prefix: false,
};

fn lenient(
    bytes: &[u8],
    rule: Rule,
    limits: &Limits,
    budget: &mut TreeBudget,
) -> Result<Option<Tree>, Error> {
    let parsed = if rule.keeps_prefix {
        xml::parse_prefix(bytes, limits, budget)
    } else {
        xml::parse_within(bytes, limits, budget)
    };
    let tree = match parsed {
        Ok(tree) => tree,
        Err(error) if error.kind() == ErrorKind::BadXml => return Ok(None),
        Err(error) => return Err(error),
    };
    let root = tree.root();
    let fits = match rule.root {
        Root::Any => true,
        Root::Local(name) => root.name() == name,
        Root::Named(ns, name) => root.is(ns, name),
    };
    Ok(fits.then_some(tree))
}

impl Relationship {
    fn is(&self, suffix: &str) -> bool {
        self.kind
            .strip_suffix(suffix)
            .is_some_and(|rest| rest.ends_with('/'))
    }
}

fn relationships_of(tree: Option<Tree>) -> Vec<Relationship> {
    let Some(tree) = tree else {
        return Vec::new();
    };
    tree.root()
        .elements()
        .filter(|element| element.name() == "Relationship")
        .filter_map(|element| {
            Some(Relationship {
                id: element.attribute(Ns::None, "Id")?.to_string(),
                kind: element.attribute(Ns::None, "Type")?.to_string(),
                target: element.attribute(Ns::None, "Target")?.to_string(),
                external: element
                    .attribute(Ns::None, "TargetMode")
                    .is_some_and(|mode| mode.eq_ignore_ascii_case("External")),
            })
        })
        .collect()
}

fn content_types_of(tree: Option<Tree>) -> ContentTypes {
    let mut types = ContentTypes::default();
    let Some(tree) = tree else {
        return types;
    };
    for element in tree.root().elements() {
        let declared = attribute(element, "ContentType");
        if element.is(Ns::ContentTypes, "Default") {
            let extension = attribute(element, "Extension").to_ascii_lowercase();
            types.defaults.entry(extension).or_insert(declared);
        } else if element.is(Ns::ContentTypes, "Override") {
            let name = attribute(element, "PartName")
                .trim_start_matches('/')
                .to_ascii_lowercase();
            types.overrides.entry(name).or_insert(declared);
        }
    }
    types
}

fn attribute(element: Element<'_>, name: &str) -> String {
    element
        .attribute(Ns::None, name)
        .unwrap_or_default()
        .to_string()
}

fn directory(part: &str) -> &str {
    part.rsplit_once('/').map_or("", |(folder, _)| folder)
}

fn relationships_part(part: &str) -> String {
    let file = part.rsplit_once('/').map_or(part, |(_, file)| file);
    match directory(part) {
        "" => format!("_rels/{file}.rels"),
        folder => format!("{folder}/_rels/{file}.rels"),
    }
}

fn resolve(folder: &str, target: &str) -> String {
    let target = percent_decode(target);
    let (base, relative) = match target.strip_prefix('/') {
        Some(absolute) => ("", absolute),
        None => (folder, target.as_str()),
    };
    let mut segments: Vec<&str> = Vec::new();
    for segment in base.split('/').chain(relative.split('/')) {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    segments.join("/")
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while let Some(&byte) = bytes.get(at) {
        let escaped = (byte == b'%')
            .then(|| bytes.get(at.saturating_add(1)..at.saturating_add(3)))
            .flatten()
            .and_then(|digits| std::str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok())
            .filter(|value| xml::is_document_char(char::from(*value)));
        match escaped {
            Some(value) => {
                decoded.push(value);
                at = at.saturating_add(3);
            }
            None => {
                decoded.push(byte);
                at = at.saturating_add(1);
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn missing(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::MissingPart, message)
}

#[cfg(test)]
#[path = "package.test.rs"]
mod tests;
