use std::borrow::Cow;
use std::collections::HashMap;
use std::hash::BuildHasher;
use std::hash::BuildHasherDefault;
use std::hash::Hasher;
use std::hash::RandomState;

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::BytesStart;
use quick_xml::events::Event;
use quick_xml::name::NamespaceResolver;
use quick_xml::name::QName;
use quick_xml::name::ResolveResult;

use crate::error::Error;
use crate::error::ErrorKind;
use crate::limits::Limits;

use self::placement::NameFacts;
use self::placement::Placement;

mod placement;

const XMLNS: &str = "xmlns";
const MARKUP_COMPATIBILITY: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

const UNDERSTOOD: [&str; 25] = [
    "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    "http://purl.oclc.org/ooxml/wordprocessingml/main",
    "http://schemas.openxmlformats.org/drawingml/2006/main",
    "http://purl.oclc.org/ooxml/drawingml/main",
    "http://schemas.openxmlformats.org/drawingml/2006/picture",
    "http://purl.oclc.org/ooxml/drawingml/picture",
    "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing",
    "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing",
    "http://schemas.openxmlformats.org/officeDocument/2006/math",
    "http://purl.oclc.org/ooxml/officeDocument/math",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "http://purl.oclc.org/ooxml/officeDocument/relationships",
    "http://schemas.microsoft.com/office/word/2010/wordml",
    "http://schemas.microsoft.com/office/word/2012/wordml",
    "http://schemas.microsoft.com/office/word/2015/wordml/symex",
    "http://schemas.microsoft.com/office/word/2016/wordml/cid",
    "http://schemas.microsoft.com/office/word/2018/wordml",
    "http://schemas.microsoft.com/office/word/2018/wordml/cex",
    "http://schemas.microsoft.com/office/word/2020/wordml/sdtdatahash",
    "http://schemas.microsoft.com/office/word/2023/wordml/word16du",
    "http://schemas.microsoft.com/office/word/2024/wordml/sdtformatlock",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingDrawing",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingShape",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingGroup",
    "http://schemas.microsoft.com/office/word/2010/wordprocessingCanvas",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Ns {
    W,
    R,
    Rels,
    ContentTypes,
    Wp,
    A,
    Diagram,
    Chart,
    Wps,
    Vml,
    Office,
    Math,
    W14,
    W15,
    None,
    Other,
    Ignored,
}

impl Ns {
    fn of(uri: &str) -> Self {
        match uri {
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
            | "http://purl.oclc.org/ooxml/wordprocessingml/main" => Self::W,
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
            | "http://purl.oclc.org/ooxml/officeDocument/relationships" => Self::R,
            "http://schemas.openxmlformats.org/package/2006/relationships" => Self::Rels,
            "http://schemas.openxmlformats.org/package/2006/content-types" => Self::ContentTypes,
            "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
            | "http://purl.oclc.org/ooxml/drawingml/wordprocessingDrawing" => Self::Wp,
            "http://schemas.openxmlformats.org/drawingml/2006/main"
            | "http://purl.oclc.org/ooxml/drawingml/main" => Self::A,
            "http://schemas.openxmlformats.org/drawingml/2006/diagram"
            | "http://purl.oclc.org/ooxml/drawingml/diagram" => Self::Diagram,
            "http://schemas.openxmlformats.org/drawingml/2006/chart"
            | "http://purl.oclc.org/ooxml/drawingml/chart" => Self::Chart,
            "http://schemas.microsoft.com/office/word/2010/wordprocessingShape" => Self::Wps,
            "urn:schemas-microsoft-com:vml" => Self::Vml,
            "urn:schemas-microsoft-com:office:office" => Self::Office,
            "http://schemas.openxmlformats.org/officeDocument/2006/math"
            | "http://purl.oclc.org/ooxml/officeDocument/math" => Self::Math,
            "http://schemas.microsoft.com/office/word/2010/wordml" => Self::W14,
            "http://schemas.microsoft.com/office/word/2012/wordml" => Self::W15,
            _ => Self::Other,
        }
    }

    fn resolved(result: &ResolveResult<'_>) -> Self {
        match result {
            ResolveResult::Bound(namespace) => Self::of(namespace.0),
            ResolveResult::Unbound => Self::None,
            ResolveResult::Unknown(_) => Self::Other,
        }
    }
}
const NONE: u32 = u32::MAX;
const NAME_OVERHEAD: usize = 64;

#[derive(Clone, Copy, Debug)]
struct ElementData {
    ns: Ns,
    name: u32,
    attributes: u32,
    attribute_count: u32,
    first_child: u32,
    next: u32,
}

#[derive(Clone, Copy, Debug)]
struct TextData {
    start: u32,
    len: u32,
    next: u32,
}

#[derive(Clone, Copy, Debug)]
enum NodeData {
    Element(ElementData),
    Text(TextData),
}

impl NodeData {
    fn set_next(&mut self, next: u32) {
        match self {
            Self::Element(element) => element.next = next,
            Self::Text(text) => text.next = next,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct AttributeData {
    ns: Ns,
    name: u32,
    start: u32,
    len: u32,
}

#[derive(Debug)]
pub(crate) struct Tree {
    nodes: Vec<NodeData>,
    attributes: Vec<AttributeData>,
    text: String,
    name_text: String,
    name_spans: Vec<(u32, u32)>,
    name_next: Vec<u32>,
    name_facts: Vec<NameFacts>,
    name_ids: HashMap<u64, u32, BuildHasherDefault<KeyedHash>>,
    name_seed: NameSeed,
    root: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Element<'t> {
    tree: &'t Tree,
    data: &'t ElementData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Child<'t> {
    Element(Element<'t>),
    Text(&'t str),
}

#[derive(Clone, Copy)]
pub(crate) struct Children<'t> {
    tree: &'t Tree,
    next: u32,
}

#[derive(Debug)]
pub(crate) struct TreeBudget {
    remaining: u64,
    limit: u64,
}

impl TreeBudget {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            remaining: limits.max_tree_bytes,
            limit: limits.max_tree_bytes,
        }
    }

    pub(crate) fn remaining(&self) -> u64 {
        self.remaining
    }

    pub(crate) fn charge(&mut self, bytes: usize) -> Result<(), Error> {
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        self.remaining = self.remaining.checked_sub(bytes).ok_or_else(|| {
            Error::new(
                ErrorKind::LimitExceeded,
                format!("the parsed XML would hold more than {} bytes", self.limit),
            )
        })?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct Chain {
    first: u32,
    last: u32,
}

impl Chain {
    const EMPTY: Self = Self {
        first: NONE,
        last: NONE,
    };
}

#[derive(Clone, Copy)]
enum Kind {
    Element(u32),
    Alternate,
    Choice { understood: bool },
    Fallback,
}

struct Open {
    kind: Kind,
    placement: Placement,
    lifted: Chain,
    vacated: bool,
    children: Chain,
    selected: Option<Chain>,
    fallback: Option<Chain>,
}

impl Open {
    fn new(kind: Kind) -> Self {
        Self {
            kind,
            placement: Placement::default(),
            lifted: Chain::EMPTY,
            vacated: false,
            children: Chain::EMPTY,
            selected: None,
            fallback: None,
        }
    }
}

pub(crate) fn index_of(length: usize) -> Result<u32, Error> {
    u32::try_from(length)
        .ok()
        .filter(|index| *index != NONE)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::LimitExceeded,
                "a part holds more nodes or text than the parser can index",
            )
        })
}

#[derive(Default)]
struct KeyedHash(u64);

impl Hasher for KeyedHash {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        self.0 = value;
    }
}

#[derive(Debug)]
struct NameSeed {
    start: u64,
    multiplier: u64,
}

impl NameSeed {
    fn new() -> Self {
        let random = RandomState::new();
        Self {
            start: random.hash_one(0_u8),
            multiplier: random.hash_one(1_u8) | 1,
        }
    }

    fn hash(&self, name: &str) -> u64 {
        let length = u64::try_from(name.len()).unwrap_or(u64::MAX);
        let mut hash = self.start ^ length;
        let (chunks, rest) = name.as_bytes().as_chunks::<8>();
        for chunk in chunks {
            hash = self.fold(hash ^ u64::from_le_bytes(*chunk));
        }
        let mut word = [0; 8];
        if let Some(head) = word.get_mut(..rest.len()) {
            head.copy_from_slice(rest);
        }
        self.fold(self.fold(hash ^ u64::from_le_bytes(word)) ^ self.start)
    }

    fn fold(&self, value: u64) -> u64 {
        let product = u128::from(value) * u128::from(self.multiplier);
        (product as u64) ^ ((product >> 64) as u64)
    }
}

impl Tree {
    fn new() -> Self {
        Self {
            nodes: Vec::new(),
            attributes: Vec::new(),
            text: String::new(),
            name_text: String::new(),
            name_spans: Vec::new(),
            name_next: Vec::new(),
            name_facts: Vec::new(),
            name_ids: HashMap::default(),
            name_seed: NameSeed::new(),
            root: 0,
        }
    }

    pub(crate) fn top_level(&self) -> impl Iterator<Item = Element<'_>> {
        Children {
            tree: self,
            next: u32::try_from(self.root).unwrap_or(NONE),
        }
        .filter_map(|child| match child {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        })
    }

    pub(crate) fn root(&self) -> Element<'_> {
        match self.nodes.get(self.root) {
            Some(NodeData::Element(data)) => Element { tree: self, data },
            _ => unreachable!("a parsed tree has an element root"),
        }
    }

    fn name_of(&self, id: u32) -> &str {
        let (start, len) = self.name_spans.get(id as usize).copied().unwrap_or((0, 0));
        let start = start as usize;
        self.name_text
            .get(start..start.saturating_add(len as usize))
            .unwrap_or_default()
    }

    pub(crate) fn has_name(&self, name: &str) -> bool {
        let mut candidate = self
            .name_ids
            .get(&self.name_seed.hash(name))
            .copied()
            .unwrap_or(NONE);
        while candidate != NONE {
            if self.name_of(candidate) == name {
                return true;
            }
            candidate = self
                .name_next
                .get(candidate as usize)
                .copied()
                .unwrap_or(NONE);
        }
        false
    }

    fn intern(&mut self, name: &str, budget: &mut TreeBudget) -> Result<u32, Error> {
        let hash = self.name_seed.hash(name);
        let first = self.name_ids.get(&hash).copied();
        let mut candidate = first.unwrap_or(NONE);
        while candidate != NONE {
            if self.name_of(candidate) == name {
                return Ok(candidate);
            }
            candidate = self
                .name_next
                .get(candidate as usize)
                .copied()
                .unwrap_or(NONE);
        }
        budget.charge(name.len().saturating_mul(2).saturating_add(NAME_OVERHEAD))?;
        let id = index_of(self.name_spans.len())?;
        let start = index_of(self.name_text.len())?;
        let len = index_of(name.len())?;
        self.name_text.push_str(name);
        self.name_spans.push((start, len));
        self.name_next.push(first.unwrap_or(NONE));
        self.name_facts.push(NameFacts::of(name));
        self.name_ids.insert(hash, id);
        Ok(id)
    }

    fn add_value(&mut self, value: &str) -> Result<(u32, u32), Error> {
        let start = index_of(self.text.len())?;
        let len = index_of(value.len())?;
        index_of(self.text.len().saturating_add(value.len()))?;
        self.text.push_str(value);
        Ok((start, len))
    }

    fn add_attribute(
        &mut self,
        ns: Ns,
        name: &str,
        value: &str,
        budget: &mut TreeBudget,
    ) -> Result<(), Error> {
        budget.charge(size_of::<AttributeData>().saturating_add(value.len()))?;
        let name = self.intern(name, budget)?;
        let (start, len) = self.add_value(value)?;
        index_of(self.attributes.len().saturating_add(1))?;
        self.attributes.push(AttributeData {
            ns,
            name,
            start,
            len,
        });
        Ok(())
    }

    fn add_element(
        &mut self,
        ns: Ns,
        name: &str,
        attributes: (u32, u32),
        budget: &mut TreeBudget,
    ) -> Result<u32, Error> {
        budget.charge(size_of::<NodeData>())?;
        let name = self.intern(name, budget)?;
        let index = index_of(self.nodes.len())?;
        self.nodes.push(NodeData::Element(ElementData {
            ns,
            name,
            attributes: attributes.0,
            attribute_count: attributes.1,
            first_child: NONE,
            next: NONE,
        }));
        Ok(index)
    }

    fn link(&mut self, chain: &mut Chain, node: u32) {
        match self.nodes.get_mut(chain.last as usize) {
            Some(last) => last.set_next(node),
            None => chain.first = node,
        }
        chain.last = node;
    }

    fn splice(&mut self, chain: &mut Chain, tail: Chain) {
        if tail.first == NONE {
            return;
        }
        match self.nodes.get_mut(chain.last as usize) {
            Some(last) => {
                last.set_next(tail.first);
                chain.last = tail.last;
            }
            None => *chain = tail,
        }
    }

    fn add_text(
        &mut self,
        chain: &mut Chain,
        chunk: &str,
        budget: &mut TreeBudget,
    ) -> Result<(), Error> {
        let end = self.text.len();
        if let Some(NodeData::Text(last)) = self.nodes.get_mut(chain.last as usize)
            && last.start as usize + last.len as usize == end
        {
            budget.charge(chunk.len())?;
            let len = index_of(chunk.len().saturating_add(last.len as usize))?;
            index_of(end.saturating_add(chunk.len()))?;
            last.len = len;
            self.text.push_str(chunk);
            return Ok(());
        }
        budget.charge(size_of::<NodeData>().saturating_add(chunk.len()))?;
        let (start, len) = self.add_value(chunk)?;
        let index = index_of(self.nodes.len())?;
        self.nodes.push(NodeData::Text(TextData {
            start,
            len,
            next: NONE,
        }));
        self.link(chain, index);
        Ok(())
    }

    fn lift_runs(&mut self, children: Chain, lifted: &mut Chain) -> (Chain, bool) {
        let mut kept = Chain::EMPTY;
        let mut any = false;
        let mut next = children.first;
        while let Some(node) = self.nodes.get(next as usize).copied() {
            let (is_run, following) = match node {
                NodeData::Element(element) => (
                    element.ns == Ns::W && self.name_of(element.name) == "r",
                    element.next,
                ),
                NodeData::Text(text) => (false, text.next),
            };
            if let Some(detached) = self.nodes.get_mut(next as usize) {
                detached.set_next(NONE);
            }
            any |= is_run;
            self.link(if is_run { &mut *lifted } else { &mut kept }, next);
            next = following;
        }
        (kept, any)
    }

    fn first_element(&self, chain: Chain) -> Option<usize> {
        let mut next = chain.first;
        while let Some(node) = self.nodes.get(next as usize) {
            match node {
                NodeData::Element(_) => return Some(next as usize),
                NodeData::Text(text) => next = text.next,
            }
        }
        None
    }
}

pub(crate) fn parse_within(
    bytes: &[u8],
    limits: &Limits,
    budget: &mut TreeBudget,
) -> Result<Tree, Error> {
    parse(bytes, limits, budget, Mode::Whole)
}

pub(crate) fn parse_main(
    bytes: &[u8],
    limits: &Limits,
    budget: &mut TreeBudget,
) -> Result<Tree, Error> {
    parse(bytes, limits, budget, Mode::Main)
}

pub(crate) fn parse_prefix(
    bytes: &[u8],
    limits: &Limits,
    budget: &mut TreeBudget,
) -> Result<Tree, Error> {
    parse(bytes, limits, budget, Mode::Prefix)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Whole,
    Prefix,
    Main,
}

struct Parsing {
    tree: Tree,
    open: Vec<Open>,
    top: Chain,
    root: Option<usize>,
    alternate_at_top: bool,
    main: bool,
}

fn parse(
    bytes: &[u8],
    limits: &Limits,
    budget: &mut TreeBudget,
    mode: Mode,
) -> Result<Tree, Error> {
    let text = decode(bytes)?;
    let mut parsing = Parsing {
        tree: Tree::new(),
        open: Vec::new(),
        top: Chain::EMPTY,
        root: None,
        alternate_at_top: false,
        main: mode == Mode::Main,
    };
    let outcome = read_events(&text, &mut parsing, limits, budget);
    let mut tree = parsing.tree;
    match outcome {
        Ok(()) => {}
        Err(error) if mode == Mode::Prefix && error.kind() == ErrorKind::BadXml => {
            if parsing.root.is_none() {
                let Some(Open {
                    kind: Kind::Element(node),
                    children,
                    ..
                }) = parsing.open.into_iter().next()
                else {
                    return Err(error);
                };
                if let Some(NodeData::Element(element)) = tree.nodes.get_mut(node as usize) {
                    element.first_child = children.first;
                }
                parsing.root = Some(node as usize);
            }
        }
        Err(error) => return Err(error),
    }
    let root = match parsing.root {
        Some(root) => root,
        None if mode == Mode::Main && parsing.alternate_at_top => {
            tree.add_element(Ns::W, "body", (0, 0), budget)? as usize
        }
        None => return Err(bad_xml("the part has no root element")),
    };
    tree.root = root;
    Ok(tree)
}

fn read_events(
    text: &str,
    parsing: &mut Parsing,
    limits: &Limits,
    budget: &mut TreeBudget,
) -> Result<(), Error> {
    let Parsing {
        tree,
        open,
        top,
        root,
        alternate_at_top,
        main,
    } = parsing;
    let mut reader = Reader::from_str(text);
    let mut names = Names::default();
    loop {
        let event = reader.read_event().map_err(bad_xml)?;
        match event {
            Event::Start(start) => {
                let declares = names.enter(&start)?;
                check_depth(open, limits)?;
                let resolved = names.element(&start, open, *main);
                let kind = open_kind(&mut names, tree, open, &start, resolved, budget)?;
                names.open_scope(declares);
                open.push(placed(tree, open, kind));
            }
            Event::Empty(start) => {
                let declares = names.enter(&start)?;
                check_depth(open, limits)?;
                let resolved = names.element(&start, open, *main);
                let kind = open_kind(&mut names, tree, open, &start, resolved, budget)?;
                names.end_empty(declares);
                *alternate_at_top |= open.is_empty() && matches!(kind, Kind::Alternate);
                let closed = placed(tree, open, kind);
                close(tree, open, top, closed, root)?;
            }
            Event::End(_) => {
                names.close_scope();
                let Some(closed) = open.pop() else {
                    return Err(bad_xml("an end tag closes no element"));
                };
                *alternate_at_top |= open.is_empty() && matches!(closed.kind, Kind::Alternate);
                close(tree, open, top, closed, root)?;
            }
            Event::Text(chunk) => push_text(tree, open, &chunk.xml10_content(), budget)?,
            Event::CData(chunk) => push_text(tree, open, &chunk.xml10_content(), budget)?,
            Event::GeneralRef(reference) => {
                let character = match reference.resolve_char_ref().map_err(bad_xml)? {
                    Some(character) => character.to_string(),
                    None => resolve_predefined_entity(&reference)
                        .ok_or_else(|| bad_xml("an entity reference names no predefined entity"))?
                        .to_string(),
                };
                push_text(tree, open, &character, budget)?;
            }
            Event::DocType(_) => return Err(bad_xml("a part declares a document type")),
            Event::Eof => break,
            Event::Comment(_) | Event::Decl(_) | Event::PI(_) => {}
        }
    }
    if !open.is_empty() {
        return Err(bad_xml("the part ends inside an element"));
    }
    Ok(())
}

fn open_kind(
    names: &mut Names,
    tree: &mut Tree,
    open: &[Open],
    start: &BytesStart<'_>,
    Resolved {
        ns,
        markup_compatibility,
    }: Resolved,
    budget: &mut TreeBudget,
) -> Result<Kind, Error> {
    let in_alternate =
        matches!(open.last(), Some(parent) if matches!(parent.kind, Kind::Alternate));
    let local = start.local_name();
    let name = local.as_ref();
    if markup_compatibility && name == "AlternateContent" {
        read_attributes(names, start, |_, _, _| Ok(()))?;
        return Ok(Kind::Alternate);
    }
    if markup_compatibility && in_alternate && name == "Choice" {
        let mut requires = None;
        read_attributes(names, start, |ns, name, value| {
            if ns == Ns::None && name == "Requires" && requires.is_none() {
                requires = Some(value.to_string());
            }
            Ok(())
        })?;
        let understood =
            requires.is_some_and(|requires| requires_understood(&names.resolver, &requires));
        return Ok(Kind::Choice { understood });
    }
    if markup_compatibility && in_alternate && name == "Fallback" {
        read_attributes(names, start, |_, _, _| Ok(()))?;
        return Ok(Kind::Fallback);
    }
    let first = index_of(tree.attributes.len())?;
    let count = read_attributes(names, start, |ns, name, value| {
        tree.add_attribute(ns, name, value, budget)
    })?;
    Ok(Kind::Element(tree.add_element(
        ns,
        name,
        (first, count),
        budget,
    )?))
}

fn placed(tree: &Tree, open: &[Open], kind: Kind) -> Open {
    let parent = open.last().map(|parent| &parent.placement);
    let placement = match kind {
        Kind::Element(node) => match tree.nodes.get(node as usize) {
            Some(NodeData::Element(element)) => {
                let facts = tree
                    .name_facts
                    .get(element.name as usize)
                    .copied()
                    .unwrap_or_default();
                Placement::of(element.ns, facts, parent, open.len())
            }
            _ => Placement::default(),
        },
        _ => Placement::inherited(parent),
    };
    Open {
        placement,
        ..Open::new(kind)
    }
}

const MAX_CACHED_PREFIXES: usize = 16;

#[derive(Default)]
struct Names {
    resolver: NamespaceResolver,
    entries: Vec<(Box<str>, Resolved)>,
    scopes: Vec<bool>,
}

#[derive(Clone, Copy)]
struct Resolved {
    ns: Ns,
    markup_compatibility: bool,
}

impl Names {
    fn enter(&mut self, start: &BytesStart<'_>) -> Result<bool, Error> {
        let declares = start.attributes_raw().contains(XMLNS);
        if declares {
            self.entries.clear();
            self.resolver.push(start).map_err(bad_xml)?;
        }
        Ok(declares)
    }

    fn open_scope(&mut self, declares: bool) {
        self.scopes.push(declares);
    }

    fn end_empty(&mut self, declares: bool) {
        if declares {
            self.entries.clear();
            self.resolver.pop();
        }
    }

    fn close_scope(&mut self) {
        if self.scopes.pop() == Some(true) {
            self.entries.clear();
            self.resolver.pop();
        }
    }

    fn element(&mut self, start: &BytesStart<'_>, open: &[Open], main: bool) -> Resolved {
        let name = start.name();
        let key = name.prefix().map_or("", |prefix| prefix.into_inner());
        let resolved = self.cached(key, |resolver| resolver.resolve_element(name).0);
        if main && resolved.ns == Ns::Other && is_ignorable_root(&self.resolver, open, start) {
            Resolved {
                ns: Ns::Ignored,
                ..resolved
            }
        } else {
            resolved
        }
    }

    fn attribute<'a>(&mut self, key: QName<'a>) -> (Ns, &'a str) {
        let local = key.local_name().into_inner();
        let Some(prefix) = key.prefix() else {
            return (Ns::None, local);
        };
        let resolved = self.cached(prefix.into_inner(), |resolver| {
            resolver.resolve_attribute(key).0
        });
        (resolved.ns, local)
    }

    fn cached(
        &mut self,
        key: &str,
        resolve: impl FnOnce(&NamespaceResolver) -> ResolveResult<'_>,
    ) -> Resolved {
        if let Some((_, resolved)) = self
            .entries
            .iter()
            .find(|(prefix, _)| prefix.as_ref() == key)
        {
            return *resolved;
        }
        let result = resolve(&self.resolver);
        let found = Resolved {
            ns: Ns::resolved(&result),
            markup_compatibility: matches!(&result, ResolveResult::Bound(namespace) if namespace.0 == MARKUP_COMPATIBILITY),
        };
        if self.entries.len() < MAX_CACHED_PREFIXES {
            self.entries.push((key.into(), found));
        }
        found
    }
}

fn is_ignorable_root(resolver: &NamespaceResolver, open: &[Open], start: &BytesStart<'_>) -> bool {
    if open
        .iter()
        .any(|parent| matches!(parent.kind, Kind::Element(_)))
    {
        return false;
    }
    let Some(prefix) = start.name().prefix() else {
        return false;
    };
    start.attributes().flatten().any(|attribute| {
        let (resolved, local) = resolver.resolve_attribute(attribute.key);
        matches!(&resolved, ResolveResult::Bound(namespace) if namespace.0 == MARKUP_COMPATIBILITY)
            && local.as_ref() == "Ignorable"
            && attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .is_ok_and(|value| {
                    value
                        .split_ascii_whitespace()
                        .any(|token| token == prefix.as_ref())
                })
    })
}

fn read_attributes(
    names: &mut Names,
    start: &BytesStart<'_>,
    mut each: impl FnMut(Ns, &str, &str) -> Result<(), Error>,
) -> Result<u32, Error> {
    let mut count: u32 = 0;
    for attribute in start.attributes() {
        let attribute = attribute.map_err(bad_xml)?;
        if attribute
            .key
            .0
            .strip_prefix(XMLNS)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
        {
            continue;
        }
        let (ns, local) = names.attribute(attribute.key);
        let value = attribute
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(bad_xml)?;
        each(ns, local, &without_control_characters(&value))?;
        count = count.saturating_add(1);
    }
    Ok(count)
}

fn check_depth(open: &[Open], limits: &Limits) -> Result<(), Error> {
    if open.len() >= limits.max_depth {
        return Err(Error::new(
            ErrorKind::LimitExceeded,
            format!("XML nests deeper than {} elements", limits.max_depth),
        ));
    }
    Ok(())
}

fn requires_understood(resolver: &NamespaceResolver, requires: &str) -> bool {
    let mut any = false;
    for prefix in requires.split_ascii_whitespace() {
        any = true;
        let probe = format!("{prefix}:x");
        let (resolved, _) = resolver.resolve_element(QName(&probe));
        match resolved {
            ResolveResult::Bound(namespace) if UNDERSTOOD.contains(&namespace.0) => {}
            _ => return false,
        }
    }
    any
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return utf8(rest);
    }
    let utf16 = |rest: &[u8], unit: fn([u8; 2]) -> u16| {
        let units = rest
            .chunks(2)
            .map(|pair| match pair {
                [a, b] => Ok(unit([*a, *b])),
                _ => Err(bad_xml("a UTF-16 part has an odd length")),
            })
            .collect::<Result<Vec<u16>, Error>>()?;
        String::from_utf16(&units)
            .map(Cow::Owned)
            .map_err(|_| bad_xml("a UTF-16 part holds an unpaired surrogate"))
    };
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return utf16(rest, u16::from_be_bytes);
    }
    utf8(bytes)
}

fn utf8(bytes: &[u8]) -> Result<Cow<'_, str>, Error> {
    std::str::from_utf8(bytes)
        .map(Cow::Borrowed)
        .map_err(|_| bad_xml("a part is not UTF-8"))
}

fn close(
    tree: &mut Tree,
    open: &mut [Open],
    top: &mut Chain,
    closed: Open,
    root: &mut Option<usize>,
) -> Result<(), Error> {
    let at_top = open.is_empty();
    let found = match closed.kind {
        Kind::Choice { understood } => {
            if let Some(parent) = open.last_mut()
                && understood
                && parent.selected.is_none()
            {
                parent.selected = Some(closed.children);
            }
            return Ok(());
        }
        Kind::Fallback => {
            if let Some(parent) = open.last_mut()
                && parent.fallback.is_none()
            {
                parent.fallback = Some(closed.children);
            }
            return Ok(());
        }
        Kind::Element(_) if closed.placement.dissolves => {
            if let Some(parent) = open.last_mut() {
                tree.splice(&mut parent.children, closed.children);
            }
            None
        }
        Kind::Element(node) => {
            let mut children = closed.children;
            if let Some(target) = closed.placement.lifts_to.and_then(|at| open.get_mut(at)) {
                let (kept, any) = tree.lift_runs(children, &mut target.lifted);
                children = kept;
                if any
                    && let Some(parent) = open.last_mut()
                    && parent.placement.section
                {
                    parent.vacated = true;
                }
            }
            if closed.vacated {
                return Ok(());
            }
            if let Some(NodeData::Element(element)) = tree.nodes.get_mut(node as usize) {
                element.first_child = children.first;
            }
            let chain = open
                .last_mut()
                .map_or(&mut *top, |parent| &mut parent.children);
            tree.link(chain, node);
            tree.splice(chain, closed.lifted);
            Some(node as usize)
        }
        Kind::Alternate => {
            let replacement = closed.selected.or(closed.fallback).unwrap_or(Chain::EMPTY);
            let chain = open
                .last_mut()
                .map_or(&mut *top, |parent| &mut parent.children);
            tree.splice(chain, replacement);
            tree.first_element(replacement)
        }
    };
    if at_top && let Some(found) = found {
        if root.is_some() {
            return Err(bad_xml("the part has more than one root element"));
        }
        *root = Some(found);
    }
    Ok(())
}

fn push_text(
    tree: &mut Tree,
    open: &mut [Open],
    chunk: &str,
    budget: &mut TreeBudget,
) -> Result<(), Error> {
    let Some(parent) = open.last_mut() else {
        return Ok(());
    };
    if matches!(parent.kind, Kind::Alternate) || parent.placement.dissolves {
        return Ok(());
    }
    let chunk = without_control_characters(chunk);
    tree.add_text(&mut parent.children, &chunk, budget)
}

pub(crate) fn is_document_char(character: char) -> bool {
    character >= ' ' || matches!(character, '\t' | '\n' | '\r')
}

fn without_control_characters(text: &str) -> Cow<'_, str> {
    let forbidden = |character: char| !is_document_char(character);
    if text.contains(forbidden) {
        Cow::Owned(
            text.chars()
                .filter(|character| !forbidden(*character))
                .collect(),
        )
    } else {
        Cow::Borrowed(text)
    }
}

fn bad_xml(error: impl std::fmt::Display) -> Error {
    Error::new(ErrorKind::BadXml, format!("bad XML: {error}"))
}

impl<'t> Element<'t> {
    pub(crate) fn ns(self) -> Ns {
        self.data.ns
    }

    pub(crate) fn name(self) -> &'t str {
        self.tree.name_of(self.data.name)
    }

    pub(crate) fn is(self, ns: Ns, name: &str) -> bool {
        self.data.ns == ns && self.name() == name
    }

    pub(crate) fn attribute(self, ns: Ns, name: &str) -> Option<&'t str> {
        let tree = self.tree;
        let first = self.data.attributes as usize;
        let end = first.saturating_add(self.data.attribute_count as usize);
        tree.attributes[first..end]
            .iter()
            .find(|attribute| attribute.ns == ns && tree.name_of(attribute.name) == name)
            .map(|attribute| tree.slice(attribute.start, attribute.len))
    }

    pub(crate) fn children(self) -> Children<'t> {
        Children {
            tree: self.tree,
            next: self.data.first_child,
        }
    }

    pub(crate) fn elements(self) -> impl Iterator<Item = Element<'t>> {
        self.children().filter_map(|child| match child {
            Child::Element(element) => Some(element),
            Child::Text(_) => None,
        })
    }

    pub(crate) fn children_named<'n>(
        self,
        ns: Ns,
        name: &'n str,
    ) -> impl Iterator<Item = Element<'t>> + 'n
    where
        't: 'n,
    {
        self.elements().filter(move |element| element.is(ns, name))
    }

    pub(crate) fn child(self, ns: Ns, name: &str) -> Option<Element<'t>> {
        self.elements().find(|element| element.is(ns, name))
    }

    pub(crate) fn properties(self, container: &'static str) -> Properties<'t> {
        let blank = Entry {
            name: "",
            element: self,
        };
        let mut entries = Entries::Inline([blank; INLINE_PROPERTIES], 0);
        for holder in self
            .elements()
            .filter(|element| element.is(Ns::W, container))
        {
            for property in holder.elements().filter(|element| element.ns() == Ns::W) {
                entries.push(property);
            }
        }
        Properties { entries }
    }

    pub(crate) fn text(self) -> String {
        let mut text = String::new();
        for child in self.children() {
            match child {
                Child::Text(chunk) => text.push_str(chunk),
                Child::Element(element) => text.push_str(&element.text()),
            }
        }
        text
    }
}

const INLINE_PROPERTIES: usize = 6;

#[derive(Clone, Copy)]
struct Entry<'t> {
    name: &'t str,
    element: Element<'t>,
}

enum Entries<'t> {
    Inline([Entry<'t>; INLINE_PROPERTIES], usize),
    Heap(Vec<Entry<'t>>),
}

impl<'t> Entries<'t> {
    fn push(&mut self, element: Element<'t>) {
        let element = Entry {
            name: element.name(),
            element,
        };
        match self {
            Entries::Inline(items, len) if *len < INLINE_PROPERTIES => {
                items[*len] = element;
                *len += 1;
            }
            Entries::Inline(items, _) => {
                let mut all = items.to_vec();
                all.push(element);
                *self = Entries::Heap(all);
            }
            Entries::Heap(all) => all.push(element),
        }
    }

    fn as_slice(&self) -> &[Entry<'t>] {
        match self {
            Entries::Inline(items, len) => &items[..*len],
            Entries::Heap(all) => all,
        }
    }
}

pub(crate) struct Properties<'t> {
    entries: Entries<'t>,
}

impl<'t> Properties<'t> {
    pub(crate) fn all<'n>(&'n self, name: &'n str) -> impl Iterator<Item = Element<'t>> + 'n {
        self.entries
            .as_slice()
            .iter()
            .filter(move |entry| entry.name == name)
            .map(|entry| entry.element)
    }

    pub(crate) fn child(&self, name: &str) -> Option<Element<'t>> {
        self.entries
            .as_slice()
            .iter()
            .rev()
            .find(|entry| entry.name == name)
            .map(|entry| entry.element)
    }
}

impl Tree {
    fn slice(&self, start: u32, len: u32) -> &str {
        let start = start as usize;
        &self.text[start..start + len as usize]
    }
}

impl<'t> Iterator for Children<'t> {
    type Item = Child<'t>;

    fn next(&mut self) -> Option<Child<'t>> {
        let tree = self.tree;
        match tree.nodes.get(self.next as usize)? {
            NodeData::Element(data) => {
                self.next = data.next;
                Some(Child::Element(Element { tree, data }))
            }
            NodeData::Text(text) => {
                self.next = text.next;
                Some(Child::Text(tree.slice(text.start, text.len)))
            }
        }
    }
}

impl PartialEq for Element<'_> {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.data, other.data)
    }
}

impl Eq for Element<'_> {}

impl std::fmt::Debug for Element<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "<{}>", self.name())
    }
}

#[cfg(test)]
#[path = "xml.test.rs"]
mod tests;
