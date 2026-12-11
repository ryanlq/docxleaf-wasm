#[derive(Debug)]
struct Level {
    depth: u8,
    ordered: bool,
    next: u32,
}

impl Level {
    fn takes(&self, number: Option<u32>) -> bool {
        match number {
            Some(number) => self.ordered && number == self.next,
            None => !self.ordered,
        }
    }

    fn close(&self, html: &mut String) {
        html.push_str(if self.ordered {
            "</li></ol>"
        } else {
            "</li></ul>"
        });
    }
}

#[derive(Debug, Default)]
pub(super) struct CellList {
    html: String,
    levels: Vec<Level>,
}

impl CellList {
    pub(super) fn is_empty(&self) -> bool {
        self.html.is_empty()
    }

    pub(super) fn push(&mut self, depth: u8, number: Option<u32>, text: &str) {
        while self.levels.last().is_some_and(|level| level.depth > depth) {
            self.close_top();
        }
        match self.levels.last() {
            Some(level) if level.depth == depth && level.takes(number) => {
                self.html.push_str("</li>");
            }
            Some(level) if level.depth == depth => {
                self.close_top();
                self.open(depth, number);
            }
            _ => self.open(depth, number),
        }
        self.html.push_str("<li>");
        self.html.push_str(text);
        if let Some(level) = self.levels.last_mut() {
            level.next = number.map_or(0, |number| number.saturating_add(1));
        }
    }

    pub(super) fn finish(mut self) -> String {
        while !self.levels.is_empty() {
            self.close_top();
        }
        self.html
    }

    fn close_top(&mut self) {
        if let Some(level) = self.levels.pop() {
            level.close(&mut self.html);
        }
    }

    fn open(&mut self, depth: u8, number: Option<u32>) {
        match number {
            Some(1) => self.html.push_str("<ol>"),
            Some(start) => {
                self.html.push_str("<ol start=\"");
                self.html.push_str(&start.to_string());
                self.html.push_str("\">");
            }
            None => self.html.push_str("<ul>"),
        }
        self.levels.push(Level {
            depth,
            ordered: number.is_some(),
            next: 0,
        });
    }
}

#[cfg(test)]
#[path = "cell_list.test.rs"]
mod tests;
