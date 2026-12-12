use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::HashMap;

use crate::lists::MAX_LIST_DEPTH;
use crate::model::Block;
use crate::model::Cell;
use crate::model::Inline;
use crate::model::Marker;
use crate::model::Paragraph;
use crate::model::Role;
use crate::model::Row;
use crate::model::Table;
use crate::model::TextStyle;
use crate::xml::Element;
use crate::xml::Ns;

const MAX_CHART_CELLS: usize = 100_000;
const REFERENCES: [&str; 5] = ["strRef", "numRef", "multiLvlStrRef", "strLit", "numLit"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PointKind {
    Content,
    Root,
    Other,
}

struct Point {
    kind: PointKind,
    text: String,
}

pub(super) fn diagram_blocks(root: Element<'_>) -> Vec<Block> {
    if !root.is(Ns::Diagram, "dataModel") {
        return Vec::new();
    }
    let mut points: Vec<Point> = Vec::new();
    let mut index: HashMap<&str, usize> = HashMap::new();
    let listed = root
        .child(Ns::Diagram, "ptLst")
        .into_iter()
        .flat_map(Element::elements)
        .filter(|element| element.is(Ns::Diagram, "pt"));
    for element in listed {
        let kind = match element.attribute(Ns::None, "type") {
            Some("doc") => PointKind::Root,
            Some("pres" | "parTrans" | "sibTrans") => PointKind::Other,
            _ => PointKind::Content,
        };
        let text = element
            .child(Ns::Diagram, "t")
            .map(paragraphs_text)
            .unwrap_or_default();
        if let Some(id) = element.attribute(Ns::None, "modelId") {
            index.entry(id).or_insert(points.len());
        }
        points.push(Point { kind, text });
    }

    let mut children: Vec<Vec<(i64, usize)>> = vec![Vec::new(); points.len()];
    let connections = root
        .child(Ns::Diagram, "cxnLst")
        .into_iter()
        .flat_map(Element::elements)
        .filter(|element| element.is(Ns::Diagram, "cxn"));
    for connection in connections {
        if !matches!(connection.attribute(Ns::None, "type"), None | Some("parOf")) {
            continue;
        }
        let at = |name| {
            connection
                .attribute(Ns::None, name)
                .and_then(|id| index.get(id))
                .copied()
        };
        let (Some(source), Some(destination)) = (at("srcId"), at("destId")) else {
            continue;
        };
        let order = connection
            .attribute(Ns::None, "srcOrd")
            .and_then(|order| order.trim().parse().ok())
            .unwrap_or(0);
        if let Some(siblings) = children.get_mut(source) {
            siblings.push((order, destination));
        }
    }
    for siblings in &mut children {
        siblings.sort_by_key(|(order, _)| *order);
    }

    let mut visited = vec![false; points.len()];
    let mut walk: Vec<(usize, usize)> = Vec::new();
    if let Some(start) = points
        .iter()
        .position(|point| point.kind == PointKind::Root)
    {
        let mut stack = vec![(start, 0usize)];
        while let Some((at, depth)) = stack.pop() {
            let Some(seen) = visited.get_mut(at) else {
                continue;
            };
            if std::mem::replace(seen, true) {
                continue;
            }
            walk.push((at, depth));
            for (_, child) in children.get(at).into_iter().flatten().rev() {
                stack.push((*child, depth.saturating_add(1)));
            }
        }
    }
    for (at, seen) in visited.iter().enumerate() {
        if !seen {
            walk.push((at, 1));
        }
    }

    walk.into_iter()
        .filter_map(|(at, depth)| {
            let point = points.get(at)?;
            if point.kind != PointKind::Content || point.text.is_empty() {
                return None;
            }
            let depth = depth
                .saturating_sub(1)
                .min(MAX_LIST_DEPTH.saturating_sub(1));
            Some(Block::Paragraph(Paragraph {
                role: Role::ListItem {
                    depth: u8::try_from(depth).unwrap_or(u8::MAX),
                    marker: Marker::Bullet,
                },
                inlines: vec![plain(&point.text, TextStyle::default())],
                ..Default::default()
            }))
        })
        .collect()
}

struct Series {
    name: String,
    categories: Vec<(u64, String)>,
    values: Vec<(u64, String)>,
}

pub(super) fn chart_blocks(root: Element<'_>) -> Vec<Block> {
    let Some(chart) = root.child(Ns::Chart, "chart") else {
        return Vec::new();
    };
    let mut blocks = Vec::new();
    let title = chart
        .child(Ns::Chart, "title")
        .map(title_text)
        .unwrap_or_default();
    if !title.is_empty() {
        blocks.push(Block::Paragraph(Paragraph {
            role: Role::Body,
            inlines: vec![plain(
                &title,
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            )],
            ..Default::default()
        }));
    }
    let plot_area = chart.child(Ns::Chart, "plotArea");
    let axes = Axes::read(plot_area);
    let series: Vec<Series> = plot_area
        .into_iter()
        .flat_map(Element::elements)
        .filter(|plot| plot.ns() == Ns::Chart && plot.name().ends_with("Chart"))
        .flat_map(Element::elements)
        .filter(|element| element.is(Ns::Chart, "ser"))
        .enumerate()
        .map(|(number, element)| read_series(element, number))
        .collect();
    let mut others = axes.others;
    if !series.is_empty() {
        blocks.push(Block::Table(series_table(&series, &axes.across)));
    } else if !axes.across.is_empty() {
        others.insert(0, ("Category axis", axes.across));
    }
    for (label, title) in others {
        blocks.push(Block::Paragraph(Paragraph {
            role: Role::Body,
            inlines: vec![
                plain(
                    &format!("{label}:"),
                    TextStyle {
                        italic: true,
                        ..TextStyle::default()
                    },
                ),
                plain(&format!(" {title}"), TextStyle::default()),
            ],
            ..Default::default()
        }));
    }
    blocks
}

#[derive(Default)]
struct Axes {
    across: String,
    others: Vec<(&'static str, String)>,
}

impl Axes {
    fn read(plot_area: Option<Element<'_>>) -> Self {
        let mut axes = Self::default();
        let shown = plot_area
            .into_iter()
            .flat_map(Element::elements)
            .filter(|axis| axis.ns() == Ns::Chart && axis.name().ends_with("Ax"))
            .filter(|axis| !axis.child(Ns::Chart, "delete").is_some_and(is_on));
        let mut across_taken = false;
        let mut value_axes: Vec<(bool, String)> = Vec::new();
        for axis in shown {
            let title = axis
                .child(Ns::Chart, "title")
                .map(title_text)
                .unwrap_or_default();
            match axis.name() {
                "catAx" | "dateAx" => {
                    if !across_taken {
                        across_taken = true;
                        axes.across = title;
                    } else if !title.is_empty() {
                        axes.others.push(("Category axis", title));
                    }
                }
                "serAx" if !title.is_empty() => axes.others.push(("Series axis", title)),
                "valAx" => {
                    let horizontal = axis
                        .child(Ns::Chart, "axPos")
                        .and_then(|position| position.attribute(Ns::None, "val"))
                        .is_some_and(|position| matches!(position, "b" | "t"));
                    value_axes.push((horizontal, title));
                }
                _ => {}
            }
        }
        if !across_taken && let Some(at) = value_axes.iter().position(|(horizontal, _)| *horizontal)
        {
            axes.across = value_axes.remove(at).1;
        }
        let values = value_axes
            .into_iter()
            .map(|(_, title)| title)
            .filter(|title| !title.is_empty())
            .map(|title| ("Value axis", title));
        let mut others = values.collect::<Vec<_>>();
        others.append(&mut axes.others);
        axes.others = others;
        axes
    }
}

fn is_on(element: Element<'_>) -> bool {
    matches!(
        element.attribute(Ns::None, "val"),
        None | Some("1" | "true" | "on")
    )
}

fn read_series(element: Element<'_>, number: usize) -> Series {
    let name = element
        .child(Ns::Chart, "tx")
        .and_then(first_value)
        .map(|name| collapsed(&name))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| format!("Series {}", number.saturating_add(1)));
    let source = |first: &str, second: &str| {
        element
            .child(Ns::Chart, first)
            .or_else(|| element.child(Ns::Chart, second))
            .map(indexed_values)
            .unwrap_or_default()
    };
    Series {
        name,
        categories: source("cat", "xVal"),
        values: source("val", "yVal"),
    }
}

fn series_table(series: &[Series], across: &str) -> Table {
    let mut labels: BTreeMap<u64, String> = BTreeMap::new();
    let mut indices: BTreeSet<u64> = BTreeSet::new();
    let mut columns: Vec<HashMap<u64, &str>> = Vec::new();
    for one in series {
        for (index, label) in &one.categories {
            indices.insert(*index);
            let label = collapsed(label);
            if !label.is_empty() {
                labels.entry(*index).or_insert(label);
            }
        }
        let mut column = HashMap::new();
        for (index, value) in &one.values {
            indices.insert(*index);
            column.entry(*index).or_insert(value.as_str());
        }
        columns.push(column);
    }
    let row_limit = (MAX_CHART_CELLS / series.len().saturating_add(1)).max(1);
    let mut rows = vec![Row {
        cells: std::iter::once(collapsed(across))
            .chain(series.iter().map(|one| one.name.clone()))
            .map(|text| cell(&text))
            .collect(),
        ..Default::default()
    }];
    for index in indices.into_iter().take(row_limit) {
        let label = labels.get(&index).map(String::as_str).unwrap_or_default();
        rows.push(Row {
            cells: std::iter::once(label)
                .chain(
                    columns
                        .iter()
                        .map(|column| column.get(&index).copied().unwrap_or_default()),
                )
                .map(cell)
                .collect(),
            ..Default::default()
        });
    }
    Table {
        rows,
        ..Default::default()
    }
}

fn cell(text: &str) -> Cell {
    let blocks = if text.is_empty() {
        Vec::new()
    } else {
        vec![Block::Paragraph(Paragraph {
            role: Role::Body,
            inlines: vec![plain(text, TextStyle::default())],
            ..Default::default()
        })]
    };
    Cell {
        blocks,
        columns: 1,
        rows: 1,
        ..Default::default()
    }
}

fn plain(text: &str, style: TextStyle) -> Inline {
    Inline::Text {
        text: text.to_string(),
        style,
    }
}

fn title_text(title: Element<'_>) -> String {
    let Some(text) = title.child(Ns::Chart, "tx") else {
        return String::new();
    };
    match text.child(Ns::Chart, "rich") {
        Some(rich) => paragraphs_text(rich),
        None => first_value(text)
            .map(|value| collapsed(&value))
            .unwrap_or_default(),
    }
}

fn first_value(container: Element<'_>) -> Option<String> {
    let cached = indexed_values(container).into_iter().next();
    match cached {
        Some((_, value)) => Some(value),
        None => container.child(Ns::Chart, "v").map(Element::text),
    }
}

fn indexed_values(container: Element<'_>) -> Vec<(u64, String)> {
    let Some(reference) = container
        .elements()
        .find(|element| element.ns() == Ns::Chart && REFERENCES.contains(&element.name()))
    else {
        return Vec::new();
    };
    let cache = match reference.name() {
        "strLit" | "numLit" => Some(reference),
        _ => reference
            .elements()
            .find(|element| element.ns() == Ns::Chart && element.name().ends_with("Cache")),
    };
    match cache {
        Some(cache) if cache.name() == "multiLvlStrCache" => levelled_values(cache),
        other => other.map(points_of).unwrap_or_default(),
    }
}

fn levelled_values(cache: Element<'_>) -> Vec<(u64, String)> {
    let levels: Vec<Element<'_>> = cache
        .elements()
        .filter(|element| element.is(Ns::Chart, "lvl"))
        .collect();
    let Some((inner, outer)) = levels.split_first() else {
        return Vec::new();
    };
    let mut leaves = points_of(*inner);
    leaves.sort_by_key(|(index, _)| *index);
    let mut prefixes: Vec<Vec<String>> = vec![Vec::new(); leaves.len()];
    for level in outer.iter().rev() {
        for (index, label) in points_of(*level) {
            let first = leaves.partition_point(|(leaf, _)| *leaf < index);
            if let Some(prefix) = prefixes.get_mut(first) {
                prefix.push(label);
            }
        }
    }
    leaves
        .into_iter()
        .zip(prefixes)
        .map(|((index, leaf), mut prefix)| {
            prefix.push(leaf);
            (index, prefix.join(" / "))
        })
        .collect()
}

fn points_of(container: Element<'_>) -> Vec<(u64, String)> {
    container
        .elements()
        .filter(|element| element.is(Ns::Chart, "pt"))
        .filter_map(|point| {
            let index = point.attribute(Ns::None, "idx")?.trim().parse().ok()?;
            let value = point.child(Ns::Chart, "v")?.text();
            Some((index, value))
        })
        .collect()
}

fn paragraphs_text(container: Element<'_>) -> String {
    container
        .elements()
        .filter(|element| element.is(Ns::A, "p"))
        .map(|paragraph| {
            let mut text = String::new();
            run_text(paragraph, &mut text);
            collapsed(&text)
        })
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn run_text(element: Element<'_>, text: &mut String) {
    for child in element.elements() {
        if child.is(Ns::A, "t") {
            text.push_str(&child.text());
        } else {
            run_text(child, text);
        }
    }
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
