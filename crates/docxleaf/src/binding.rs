use std::collections::HashMap;
use std::collections::hash_map::Entry;

use quick_xml::NsReader;
use quick_xml::XmlVersion;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::Event;
use quick_xml::name::ResolveResult;

use crate::error::Error;
use crate::limits::Limits;
use crate::xml::TreeBudget;
use crate::xml::decode;
use crate::xml::index_of;
use crate::xml::is_document_char;

const DATA_STORE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/customXml";
const ATTRIBUTE: u32 = u32::MAX;
const TOP: u32 = u32::MAX;
const ELEMENT_COST: usize = 96;
const ATTRIBUTE_COST: usize = 48;
const NAME_COST: usize = 64;

#[derive(Clone, Copy)]
struct Span {
    start: u32,
    end: u32,
}

struct Pending {
    parent: u32,
    name: u32,
    position: u32,
    span: u32,
}

struct Parsed {
    elements: Vec<Pending>,
    attributes: Vec<Pending>,
}

pub(crate) struct Stores {
    names: HashMap<String, HashMap<String, u32>>,
    name_count: u32,
    paths: HashMap<(u32, u32, u32), u32>,
    first: Vec<(u32, u32)>,
    others: HashMap<(u32, u32), u32>,
    spans: Vec<Span>,
    text: String,
    values: String,
    by_id: HashMap<String, u32>,
    count: u32,
    moved: HashMap<u32, u32>,
    siblings: HashMap<(u32, u32, u32), u32>,
}

pub(crate) struct Items {
    parent: u32,
    name: u32,
    store: u32,
    first: u32,
}

impl Default for Stores {
    fn default() -> Self {
        Self {
            names: HashMap::new(),
            name_count: 0,
            paths: HashMap::new(),
            first: vec![(TOP, 0)],
            others: HashMap::new(),
            spans: Vec::new(),
            text: String::new(),
            values: String::new(),
            by_id: HashMap::new(),
            count: 0,
            moved: HashMap::new(),
            siblings: HashMap::new(),
        }
    }
}

impl Stores {
    pub(crate) fn add(
        &mut self,
        id: &str,
        bytes: &[u8],
        limits: &Limits,
        budget: &mut TreeBudget,
    ) -> Result<(), Error> {
        let key = id.trim().to_ascii_uppercase();
        if self.by_id.contains_key(&key) {
            return Ok(());
        }
        let marks = (self.spans.len(), self.text.len(), self.values.len());
        match self.parse(bytes, limits, budget) {
            Ok(Some(parsed)) => {
                self.by_id.insert(key, self.count);
                self.place(&parsed);
                self.count = self.count.saturating_add(1);
                Ok(())
            }
            outcome => {
                self.spans.truncate(marks.0);
                self.text.truncate(marks.1);
                self.values.truncate(marks.2);
                outcome.map(|_| ())
            }
        }
    }

    pub(crate) fn item_id(
        bytes: &[u8],
        limits: &Limits,
        budget: &mut TreeBudget,
    ) -> Result<Option<String>, Error> {
        let mut properties = Self::default();
        properties.add("", bytes, limits, budget)?;
        Ok(properties
            .value(
                None,
                &format!("xmlns:ds='{DATA_STORE}'"),
                "/ds:datastoreItem[1]/@ds:itemID",
            )
            .map(str::to_string))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    pub(crate) fn value(
        &self,
        store_id: Option<&str>,
        prefixes: &str,
        xpath: &str,
    ) -> Option<&str> {
        let prefixes = Prefixes::parse(prefixes);
        let path = Path::parse(xpath, &prefixes)?;
        let mut at = self.walk(&path.steps)?;
        if let End::Attribute(uri, local) = path.end {
            let name = self.name(uri, local)?;
            at = *self.paths.get(&(at, name, ATTRIBUTE))?;
        }
        let store = self.store_of(at, store_id)?;
        let span = self.span_in(at, store)?;
        let span = self.spans.get(span as usize)?;
        let buffer = match path.end {
            End::Text => &self.text,
            End::Attribute(..) => &self.values,
        };
        buffer.get(span.start as usize..span.end as usize)
    }

    pub(crate) fn items(
        &self,
        store_id: Option<&str>,
        prefixes: &str,
        xpath: &str,
    ) -> Option<Items> {
        let prefixes = Prefixes::parse(prefixes);
        let path = Path::parse(xpath, &prefixes)?;
        if !matches!(path.end, End::Text) {
            return None;
        }
        let (last, parents) = path.steps.split_last()?;
        let parent = self.walk(parents)?;
        let name = self.name(last.uri, last.local)?;
        let first = *self.paths.get(&(parent, name, 0))?;
        let store = self.store_of(first, store_id)?;
        Some(Items {
            parent,
            name,
            store,
            first,
        })
    }

    pub(crate) fn count(&self, items: &Items) -> u32 {
        self.siblings
            .get(&(items.parent, items.name, items.store))
            .copied()
            .unwrap_or(0)
    }

    pub(crate) fn item(&self, items: &Items, index: u32) -> Option<u32> {
        #[cfg(test)]
        worked(1);
        let at = *self.paths.get(&(items.parent, items.name, index))?;
        self.span_in(at, items.store).map(|_| at)
    }

    pub(crate) fn enter(&mut self, items: &Items, item: u32) -> Option<u32> {
        self.moved.insert(items.first, item)
    }

    pub(crate) fn leave(&mut self, items: &Items, outer: Option<u32>) {
        match outer {
            Some(item) => self.moved.insert(items.first, item),
            None => self.moved.remove(&items.first),
        };
    }

    fn walk(&self, steps: &[Step<'_>]) -> Option<u32> {
        let mut at = 0;
        for step in steps {
            let name = self.name(step.uri, step.local)?;
            at = *self.paths.get(&(at, name, step.position))?;
            if let Some(moved) = self.moved.get(&at) {
                at = *moved;
            }
        }
        Some(at)
    }

    fn store_of(&self, at: u32, store_id: Option<&str>) -> Option<u32> {
        let named = store_id.and_then(|id| self.by_id.get(&id.trim().to_ascii_uppercase()));
        match named {
            Some(store) => Some(*store),
            None => self.first.get(at as usize).map(|first| first.0),
        }
    }

    fn span_in(&self, at: u32, store: u32) -> Option<u32> {
        let (first_store, first_span) = *self.first.get(at as usize)?;
        if first_store == store {
            Some(first_span)
        } else {
            self.others.get(&(at, store)).copied()
        }
    }

    fn name(&self, uri: &str, local: &str) -> Option<u32> {
        self.names.get(uri)?.get(local).copied()
    }

    fn intern(&mut self, uri: &str, local: &str, budget: &mut TreeBudget) -> Result<u32, Error> {
        if let Some(name) = self.name(uri, local) {
            return Ok(name);
        }
        budget.charge(
            uri.len()
                .saturating_add(local.len())
                .saturating_mul(2)
                .saturating_add(NAME_COST),
        )?;
        let name = self.name_count;
        self.name_count = index_of(name as usize + 1)?;
        self.names
            .entry(uri.to_string())
            .or_default()
            .insert(local.to_string(), name);
        Ok(name)
    }

    fn span(&mut self, start: usize, end: usize) -> Result<u32, Error> {
        let index = index_of(self.spans.len())?;
        self.spans.push(Span {
            start: index_of(start)?,
            end: index_of(end)?,
        });
        Ok(index)
    }

    fn parse(
        &mut self,
        bytes: &[u8],
        limits: &Limits,
        budget: &mut TreeBudget,
    ) -> Result<Option<Parsed>, Error> {
        let Ok(source) = decode(bytes) else {
            return Ok(None);
        };
        let mut reader = NsReader::from_str(&source);
        let mut elements: Vec<Pending> = Vec::new();
        let mut attributes: Vec<Pending> = Vec::new();
        let mut positions: HashMap<(u32, u32), u32> = HashMap::new();
        let mut open: Vec<u32> = Vec::new();
        loop {
            let Ok((resolved, event)) = reader.read_resolved_event() else {
                return Ok(None);
            };
            let empty = matches!(event, Event::Empty(_));
            match event {
                Event::Start(start) | Event::Empty(start) => {
                    if open.len() >= limits.max_depth {
                        return Ok(None);
                    }
                    budget.charge(ELEMENT_COST)?;
                    let name = self.intern(
                        namespace(&resolved),
                        start.local_name().into_inner(),
                        budget,
                    )?;
                    let parent = open.last().copied().unwrap_or(TOP);
                    let count = positions.entry((parent, name)).or_default();
                    let position = *count;
                    *count = count.saturating_add(1);
                    let element = index_of(elements.len())?;
                    let at = self.text.len();
                    let span = self.span(at, at)?;
                    elements.push(Pending {
                        parent,
                        name,
                        position,
                        span,
                    });
                    for attribute in start.attributes().flatten() {
                        let key = attribute.key.into_inner();
                        if key == "xmlns" || key.starts_with("xmlns:") {
                            continue;
                        }
                        let (attribute_ns, local) =
                            reader.resolver().resolve_attribute(attribute.key);
                        let Ok(value) = attribute.normalized_value(XmlVersion::Implicit1_0) else {
                            return Ok(None);
                        };
                        budget.charge(ATTRIBUTE_COST.saturating_add(value.len()))?;
                        let name =
                            self.intern(namespace(&attribute_ns), local.into_inner(), budget)?;
                        let start = self.values.len();
                        self.values.push_str(&value);
                        let span = self.span(start, self.values.len())?;
                        attributes.push(Pending {
                            parent: element,
                            name,
                            position: ATTRIBUTE,
                            span,
                        });
                    }
                    if !empty {
                        open.push(element);
                    }
                }
                Event::End(_) => {
                    let Some(element) = open.pop() else {
                        return Ok(None);
                    };
                    let end = index_of(self.text.len())?;
                    if let Some(span) = elements
                        .get(element as usize)
                        .and_then(|element| self.spans.get_mut(element.span as usize))
                    {
                        span.end = end;
                    }
                }
                Event::Text(chunk) if !open.is_empty() => {
                    self.push_text(&chunk.xml10_content(), budget)?;
                }
                Event::CData(chunk) if !open.is_empty() => {
                    self.push_text(&chunk.xml10_content(), budget)?;
                }
                Event::GeneralRef(reference) if !open.is_empty() => {
                    let mut buffer = [0; 4];
                    let text = match reference.resolve_char_ref() {
                        Ok(Some(character)) => character.encode_utf8(&mut buffer),
                        Ok(None) => match resolve_predefined_entity(&reference) {
                            Some(text) => text,
                            None => return Ok(None),
                        },
                        Err(_) => return Ok(None),
                    };
                    self.push_text(text, budget)?;
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(open.is_empty().then_some(Parsed {
            elements,
            attributes,
        }))
    }

    fn push_text(&mut self, text: &str, budget: &mut TreeBudget) -> Result<(), Error> {
        budget.charge(text.len())?;
        index_of(self.text.len().saturating_add(text.len()))?;
        self.text.push_str(text);
        Ok(())
    }

    fn place(&mut self, parsed: &Parsed) {
        let store = self.count;
        let mut path_of: Vec<u32> = Vec::with_capacity(parsed.elements.len());
        for element in &parsed.elements {
            let parent = match element.parent {
                TOP => 0,
                parent => path_of.get(parent as usize).copied().unwrap_or(0),
            };
            let path = self.path(parent, element.name, element.position, store, element.span);
            path_of.push(path);
            let siblings = self
                .siblings
                .entry((parent, element.name, store))
                .or_default();
            *siblings = (*siblings).max(element.position.saturating_add(1));
        }
        for attribute in &parsed.attributes {
            let parent = path_of.get(attribute.parent as usize).copied().unwrap_or(0);
            self.path(parent, attribute.name, ATTRIBUTE, store, attribute.span);
        }
    }

    fn path(&mut self, parent: u32, name: u32, position: u32, store: u32, span: u32) -> u32 {
        let next = u32::try_from(self.first.len()).unwrap_or(u32::MAX);
        match self.paths.entry((parent, name, position)) {
            Entry::Vacant(entry) => {
                entry.insert(next);
                self.first.push((store, span));
                next
            }
            Entry::Occupied(entry) => {
                let path = *entry.get();
                let first_store = self.first.get(path as usize).map(|first| first.0);
                if first_store != Some(store) {
                    self.others.entry((path, store)).or_insert(span);
                }
                path
            }
        }
    }
}

fn namespace<'n>(resolved: &ResolveResult<'n>) -> &'n str {
    match resolved {
        ResolveResult::Bound(namespace) => namespace.0,
        _ => "",
    }
}

struct Prefixes {
    map: HashMap<String, String>,
}

impl Prefixes {
    fn parse(text: &str) -> Self {
        let mut map = HashMap::new();
        let mut rest = text;
        while let Some(at) = rest.find("xmlns:") {
            let after = rest.get(at + "xmlns:".len()..).unwrap_or_default();
            let Some(equals) = after.find('=') else {
                break;
            };
            let prefix = after.get(..equals).unwrap_or_default().trim();
            let value = after.get(equals + 1..).unwrap_or_default().trim_start();
            let Some(quote) = value
                .chars()
                .next()
                .filter(|quote| matches!(quote, '\'' | '"'))
            else {
                break;
            };
            let inner = value.get(1..).unwrap_or_default();
            let Some(close) = inner.find(quote) else {
                break;
            };
            map.insert(
                prefix.to_string(),
                inner.get(..close).unwrap_or_default().to_string(),
            );
            rest = inner.get(close + 1..).unwrap_or_default();
        }
        Self { map }
    }

    fn qualified<'p>(&'p self, name: &'p str) -> Option<(&'p str, &'p str)> {
        match name.split_once(':') {
            Some((prefix, local)) => Some((self.map.get(prefix)?.as_str(), local)),
            None => Some(("", name)),
        }
    }
}

struct Step<'p> {
    uri: &'p str,
    local: &'p str,
    position: u32,
}

#[derive(Clone, Copy)]
enum End<'p> {
    Text,
    Attribute(&'p str, &'p str),
}

struct Path<'p> {
    steps: Vec<Step<'p>>,
    end: End<'p>,
}

impl<'p> Path<'p> {
    fn parse(xpath: &'p str, prefixes: &'p Prefixes) -> Option<Self> {
        let body = xpath.trim().strip_prefix('/')?;
        let mut steps = Vec::new();
        let mut end = End::Text;
        let parts: Vec<&str> = body.split('/').collect();
        for (index, part) in parts.iter().enumerate() {
            let part = part.trim();
            let last = index + 1 == parts.len();
            if last && part == "text()" && !steps.is_empty() {
                break;
            }
            if let Some(name) = part.strip_prefix('@') {
                if !last || steps.is_empty() {
                    return None;
                }
                let (uri, local) = match name.split_once(':') {
                    Some(_) => prefixes.qualified(name)?,
                    None => ("", name),
                };
                end = End::Attribute(uri, local);
                break;
            }
            let (name, position) = match part.split_once('[') {
                Some((name, predicate)) => {
                    let number: u32 = predicate.strip_suffix(']')?.trim().parse().ok()?;
                    (name.trim(), number.checked_sub(1)?)
                }
                None => (part, 0),
            };
            if name.is_empty() || !name.chars().all(is_name_char) {
                return None;
            }
            let (uri, local) = prefixes.qualified(name)?;
            steps.push(Step {
                uri,
                local,
                position,
            });
        }
        (!steps.is_empty()).then_some(Self { steps, end })
    }
}

fn is_name_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, ':' | '_' | '-' | '.')
}

pub(crate) fn displayed(value: &str, multiline: bool) -> Vec<String> {
    let text = value.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = if multiline {
        text.split('\n').collect()
    } else {
        vec![text.as_str()]
    };
    lines
        .into_iter()
        .map(|line| {
            line.chars()
                .filter(|character| *character != '\n' && is_document_char(*character))
                .collect()
        })
        .collect()
}

#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
pub(crate) fn worked(steps: u64) {
    WORK.with(|work| work.set(work.get().saturating_add(steps)));
}

#[cfg(test)]
pub(crate) fn work() -> u64 {
    WORK.with(std::cell::Cell::get)
}

#[cfg(test)]
#[path = "binding.test.rs"]
mod tests;
