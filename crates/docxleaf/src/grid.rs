use std::collections::HashMap;
use std::mem;

use crate::model::Block;
use crate::model::Cell;
use crate::model::Row;
use crate::model::Table;

#[cfg(test)]
thread_local! {
    static WORK: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
fn worked(steps: usize) {
    WORK.with(|work| work.set(work.get().saturating_add(steps)));
}

#[cfg(test)]
pub(crate) fn work() -> usize {
    WORK.with(std::cell::Cell::get)
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Merge {
    #[default]
    None,
    First,
    Continue,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct CellShape {
    pub(crate) across: Merge,
    pub(crate) down: Merge,
    pub(crate) right: Option<i32>,
}

#[derive(Clone, Default)]
pub(crate) struct RowShape {
    pub(crate) left: i32,
    pub(crate) cells: Vec<CellShape>,
}

struct RawRow {
    shape: RowShape,
    cells: Vec<Vec<Block>>,
}

#[derive(Default)]
struct TableBuild {
    rows: Vec<RawRow>,
    cells: Vec<Vec<Block>>,
    cell: Vec<Block>,
}

impl TableBuild {
    fn end_row(&mut self, shape: Option<&RowShape>) {
        let mut cells = mem::take(&mut self.cells);
        if !self.cell.is_empty() {
            cells.push(mem::take(&mut self.cell));
        }
        let shape = shape.map_or_else(RowShape::default, |shape| {
            let used = shape.cells.len().min(cells.len());
            #[cfg(test)]
            worked(used);
            RowShape {
                left: shape.left,
                cells: shape.cells.get(..used).unwrap_or_default().to_vec(),
            }
        });
        self.rows.push(RawRow { shape, cells });
    }

    fn finish(mut self, shape: Option<&RowShape>) -> Option<Table> {
        if !self.cells.is_empty() || !self.cell.is_empty() {
            self.end_row(shape);
        }
        let mut edges: Vec<i32> = Vec::new();
        for row in &self.rows {
            #[cfg(test)]
            worked(row.shape.cells.len() + 1);
            edges.push(row.shape.left);
            edges.extend(row.shape.cells.iter().filter_map(|cell| cell.right));
        }
        edges.sort_unstable();
        edges.dedup();
        let column_of = |x: i32| edges.partition_point(|edge| *edge < x);
        let mut owners: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut rows: Vec<Row> = Vec::with_capacity(self.rows.len());
        for (row_index, raw) in self.rows.into_iter().enumerate() {
            let mut row = Row::default();
            let mut left = raw.shape.left;
            let mut column = column_of(left);
            for (index, blocks) in raw.cells.into_iter().enumerate() {
                #[cfg(test)]
                worked(1);
                let shape = raw.shape.cells.get(index).copied().unwrap_or_default();
                let span = match shape.right {
                    Some(right) if right > left => {
                        let span = column_of(right).saturating_sub(column).max(1);
                        left = right;
                        span
                    }
                    _ => 1,
                };
                let start = column;
                column = column.saturating_add(span);
                let columns = u32::try_from(span).unwrap_or(u32::MAX);
                if shape.across == Merge::Continue
                    && let Some(last) = row.cells.last_mut()
                {
                    last.columns = last.columns.saturating_add(columns);
                    continue;
                }
                if shape.down == Merge::Continue
                    && let Some((owner_row, owner_cell)) = owners.get(&start).copied()
                    && let Some(owner) = rows
                        .get_mut(owner_row)
                        .and_then(|row| row.cells.get_mut(owner_cell))
                {
                    let span = u32::try_from(row_index - owner_row + 1).unwrap_or(u32::MAX);
                    owner.rows = owner.rows.max(span);
                    continue;
                }
                owners.insert(start, (row_index, row.cells.len()));
                row.cells.push(Cell {
                    blocks,
                    columns,
                    rows: 1,
                    ..Default::default()
                });
            }
            rows.push(row);
        }
        (!rows.is_empty()).then_some(Table {
            rows,
            ..Default::default()
        })
    }
}

#[derive(Default)]
pub(crate) struct Nest {
    tables: Vec<TableBuild>,
}

impl Nest {
    pub(crate) fn reach(&mut self, level: usize, blocks: &mut Vec<Block>, shapes: &[RowShape]) {
        while self.tables.len() > level {
            let depth = self.tables.len();
            let Some(table) = self.tables.pop() else {
                break;
            };
            if let Some(table) = table.finish(shapes.get(depth - 1)) {
                let block = Block::Table(table);
                match self.tables.last_mut() {
                    Some(parent) => parent.cell.push(block),
                    None => blocks.push(block),
                }
            }
        }
        while self.tables.len() < level {
            self.tables.push(TableBuild::default());
        }
    }

    pub(crate) fn place(
        &mut self,
        block: Block,
        level: usize,
        blocks: &mut Vec<Block>,
        shapes: &[RowShape],
    ) {
        self.reach(level, blocks, shapes);
        match self.tables.last_mut() {
            Some(table) => table.cell.push(block),
            None => blocks.push(block),
        }
    }

    pub(crate) fn end_cell(&mut self, level: usize, blocks: &mut Vec<Block>, shapes: &[RowShape]) {
        self.reach(level, blocks, shapes);
        if let Some(table) = self.tables.last_mut() {
            let cell = mem::take(&mut table.cell);
            table.cells.push(cell);
        }
    }

    pub(crate) fn end_row(
        &mut self,
        level: usize,
        blocks: &mut Vec<Block>,
        shapes: &[RowShape],
        shape: Option<&RowShape>,
    ) {
        self.reach(level, blocks, shapes);
        if let Some(table) = self.tables.last_mut() {
            table.end_row(shape);
        }
    }
}
