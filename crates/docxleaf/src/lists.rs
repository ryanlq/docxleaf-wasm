use crate::model::Marker;
use crate::model::Role;

pub(crate) const MAX_LIST_DEPTH: usize = 9;
const DEFAULT_LEVEL_INDENT: i64 = 720;

#[derive(Default)]
pub(crate) struct Lists {
    open: Vec<OpenList>,
    base: i64,
    body_indent: i64,
    indent: i64,
    gap: bool,
}

impl Lists {
    pub(crate) fn role(
        &mut self,
        heading: Option<Role>,
        plain: Role,
        numbered: Option<(Marker, OpenList)>,
        indent: i64,
    ) -> Role {
        match (heading, numbered) {
            (None, Some((marker, item))) => Role::ListItem {
                depth: self.depth(item),
                marker,
            },
            (Some(Role::Heading { level, .. }), Some((marker, _))) => {
                self.close();
                Role::Heading {
                    level,
                    label: shown_label(&marker),
                }
            }
            (None, _) if plain == Role::Body => self
                .continued(indent)
                .map_or(plain, |depth| Role::Continuation { depth }),
            (heading, _) => {
                self.close();
                heading.unwrap_or(plain)
            }
        }
    }

    fn continued(&mut self, indent: i64) -> Option<u8> {
        self.indent = indent;
        if indent <= self.base.max(0) {
            return None;
        }
        let position = self.open.iter().rposition(|open| open.indent <= indent)?;
        u8::try_from(position).ok()
    }

    fn depth(&mut self, item: OpenList) -> u8 {
        if self.gap && !self.open.iter().any(|open| open.list == item.list) {
            self.open.clear();
        }
        if self.open.is_empty() {
            self.base = self.body_indent;
        }
        while self
            .open
            .last()
            .is_some_and(|open| open.is_deeper_than(&item))
        {
            self.open.pop();
        }
        let full = self.open.len() >= MAX_LIST_DEPTH;
        match self.open.last_mut() {
            Some(open) if open.is_level_of(&item) => *open = item,
            _ if !full => self.open.push(item),
            _ => {}
        }
        u8::try_from(self.open.len().saturating_sub(1)).unwrap_or(u8::MAX)
    }

    pub(crate) fn end(&mut self, role: &Role) {
        self.gap = false;
        match role {
            Role::Body => {
                self.open.clear();
                self.body_indent = self.indent;
            }
            Role::Continuation { depth } => self.open.truncate(usize::from(*depth) + 1),
            _ => {}
        }
    }

    pub(crate) fn close(&mut self) {
        self.open.clear();
        self.body_indent = 0;
    }

    pub(crate) fn skip(&mut self) {
        self.gap = !self.open.is_empty();
    }
}

pub(crate) struct OpenList {
    pub(crate) indent: i64,
    pub(crate) list: String,
    pub(crate) level: u8,
}

impl OpenList {
    fn is_deeper_than(&self, item: &Self) -> bool {
        self.indent > item.indent
            || (self.indent == item.indent && self.list == item.list && self.level > item.level)
    }

    fn is_level_of(&self, item: &Self) -> bool {
        self.indent == item.indent && (self.list != item.list || self.level == item.level)
    }
}

pub(crate) fn default_indent(level: u8) -> i64 {
    DEFAULT_LEVEL_INDENT.saturating_mul(i64::from(level).saturating_add(1))
}

fn shown_label(marker: &Marker) -> Option<String> {
    let label = match marker {
        Marker::Bullet => return None,
        Marker::Number(number) => format!("{number}."),
        Marker::Label(label) => label.trim().to_string(),
    };
    (!label.is_empty()).then_some(label)
}
