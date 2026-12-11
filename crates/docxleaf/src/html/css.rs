use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Display {
    None,
    Shown,
}

#[derive(Clone, Copy)]
struct Ruling {
    specificity: u8,
    order: usize,
    display: Display,
}

#[derive(Default)]
pub(crate) struct Sheet {
    tags: HashMap<String, Ruling>,
    classes: HashMap<String, Ruling>,
    tag_classes: HashMap<(String, String), Ruling>,
    ids: HashMap<String, Ruling>,
    order: usize,
}

impl Sheet {
    pub(crate) fn add(&mut self, css: &str) {
        let css = without_comments(css);
        let mut rest = css.as_str();
        while let Some(open) = rest.find(['{', ';']) {
            let selectors = rest.get(..open).unwrap_or_default().trim();
            let after = rest.get(open + 1..).unwrap_or_default();
            if rest.as_bytes().get(open) == Some(&b';') {
                rest = after;
                continue;
            }
            if selectors.starts_with('@') {
                rest = skip_block(after);
                continue;
            }
            let close = after.find('}').unwrap_or(after.len());
            let block = after.get(..close).unwrap_or_default();
            rest = after.get(close + 1..).unwrap_or_default();
            let Some(display) = display_of(block) else {
                continue;
            };
            for selector in selectors.split(',') {
                self.rule(selector.trim(), display);
            }
        }
    }

    fn rule(&mut self, selector: &str, display: Display) {
        if selector.is_empty()
            || selector.contains(|character: char| {
                !is_name_char(character) && character != '.' && character != '#'
            })
        {
            return;
        }
        self.order += 1;
        let ruling = |specificity| Ruling {
            specificity,
            order: self.order,
            display,
        };
        if let Some(id) = selector.strip_prefix('#') {
            if is_name(id) {
                self.ids.insert(id.to_string(), ruling(100));
            }
            return;
        }
        match selector.split_once('.') {
            None if is_name(selector) => {
                self.tags.insert(selector.to_ascii_lowercase(), ruling(1));
            }
            Some(("", class)) if is_name(class) => {
                self.classes.insert(class.to_string(), ruling(10));
            }
            Some((tag, class)) if is_name(tag) && is_name(class) => {
                self.tag_classes
                    .insert((tag.to_ascii_lowercase(), class.to_string()), ruling(11));
            }
            _ => {}
        }
    }

    pub(crate) fn display(
        &self,
        tag: &str,
        classes: Option<&str>,
        id: Option<&str>,
    ) -> Option<Display> {
        let mut best: Option<Ruling> = self.tags.get(tag).copied();
        let mut consider = |candidate: Option<&Ruling>| {
            if let Some(candidate) = candidate.copied()
                && best.is_none_or(|current| {
                    (candidate.specificity, candidate.order) > (current.specificity, current.order)
                })
            {
                best = Some(candidate);
            }
        };
        for class in classes.unwrap_or_default().split_ascii_whitespace() {
            consider(self.classes.get(class));
            if !self.tag_classes.is_empty() {
                consider(self.tag_classes.get(&(tag.to_string(), class.to_string())));
            }
        }
        if let Some(id) = id.map(str::trim) {
            consider(self.ids.get(id));
        }
        best.map(|ruling| ruling.display)
    }
}

fn is_name_char(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '-' | '_')
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_name_char)
}

fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(rest.get(..start).unwrap_or_default());
        let after = rest.get(start + 2..).unwrap_or_default();
        rest = after
            .find("*/")
            .and_then(|end| after.get(end + 2..))
            .unwrap_or_default();
    }
    out.push_str(rest);
    out
}

fn skip_block(after: &str) -> &str {
    let mut depth = 1usize;
    for (at, character) in after.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return after.get(at + 1..).unwrap_or_default();
                }
            }
            _ => {}
        }
    }
    ""
}

pub(crate) fn declarations(block: &str) -> impl Iterator<Item = (String, &str)> {
    block.split(';').filter_map(|declaration| {
        let (property, value) = declaration.split_once(':')?;
        let value = value.trim();
        let value = value
            .strip_suffix("!important")
            .map_or(value, str::trim_end);
        Some((property.trim().to_ascii_lowercase(), value))
    })
}

pub(crate) fn display_of(block: &str) -> Option<Display> {
    declarations(block)
        .filter(|(property, _)| property == "display")
        .last()
        .map(|(_, value)| {
            if value.eq_ignore_ascii_case("none") {
                Display::None
            } else {
                Display::Shown
            }
        })
}

#[cfg(test)]
#[path = "css.test.rs"]
mod tests;
