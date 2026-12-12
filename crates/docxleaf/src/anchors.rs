use std::collections::HashSet;
use std::mem;

use crate::model::Block;
use crate::model::Document;
use crate::model::Inline;
use crate::model::Paragraph;
use crate::model::Role;

pub(crate) fn is_anchor_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_alphanumeric() || matches!(character, '_' | '-'))
}

pub(crate) fn resolve(document: &mut Document) {
    for_each_blocks(document, &mut hoist_from_code);
    let mut targets = HashSet::new();
    for_each_inlines(document, &mut |inlines, _| {
        collect_targets(inlines, &mut targets)
    });
    let mut placed = HashSet::new();
    for_each_inlines(document, &mut |inlines, running| {
        place_anchors(inlines, running, &targets, &mut placed);
    });
    for_each_inlines(document, &mut |inlines, _| {
        unwrap_dangling(inlines, &placed)
    });
}

fn for_each_blocks(document: &mut Document, visit: &mut impl FnMut(&mut Vec<Block>)) {
    walk_lists(&mut document.blocks, visit);
    for note in &mut document.notes {
        walk_lists(&mut note.blocks, visit);
    }
    for comment in &mut document.comments {
        walk_lists(&mut comment.blocks, visit);
        for reply in &mut comment.replies {
            walk_lists(&mut reply.blocks, visit);
        }
    }
}

fn walk_lists(blocks: &mut Vec<Block>, visit: &mut impl FnMut(&mut Vec<Block>)) {
    visit(blocks);
    for block in blocks.iter_mut() {
        if let Block::Table(table) = block {
            for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                walk_lists(&mut cell.blocks, visit);
            }
        }
    }
}

fn hoist_from_code(blocks: &mut Vec<Block>) {
    let has_code_anchor = blocks.iter().any(|block| {
        matches!(block, Block::Paragraph(paragraph) if paragraph.role == Role::Code && has_anchor(&paragraph.inlines))
    });
    if !has_code_anchor {
        return;
    }
    let old = mem::take(blocks);
    let mut run = Vec::new();
    let mut anchors = Vec::new();
    for mut block in old {
        match &mut block {
            Block::Paragraph(paragraph) if paragraph.role == Role::Code => {
                take_anchors(&mut paragraph.inlines, &mut anchors);
                run.push(block);
            }
            _ => {
                flush_code_run(blocks, &mut run, &mut anchors);
                blocks.push(block);
            }
        }
    }
    flush_code_run(blocks, &mut run, &mut anchors);
}

fn flush_code_run(blocks: &mut Vec<Block>, run: &mut Vec<Block>, anchors: &mut Vec<Inline>) {
    if !anchors.is_empty() {
        blocks.push(Block::Paragraph(Paragraph {
            role: Role::Body,
            inlines: mem::take(anchors),
            ..Default::default()
        }));
    }
    blocks.append(run);
}

fn has_anchor(inlines: &[Inline]) -> bool {
    inlines.iter().any(|inline| match inline {
        Inline::Anchor(_) => true,
        Inline::Link { inlines, .. } => has_anchor(inlines),
        _ => false,
    })
}

fn take_anchors(inlines: &mut Vec<Inline>, anchors: &mut Vec<Inline>) {
    let old = mem::take(inlines);
    for mut inline in old {
        match inline {
            Inline::Anchor(_) => anchors.push(inline),
            Inline::Link {
                inlines: ref mut inner,
                ..
            } => {
                take_anchors(inner, anchors);
                inlines.push(inline);
            }
            _ => inlines.push(inline),
        }
    }
}

pub(crate) fn for_each_inlines(
    document: &mut Document,
    visit: &mut impl FnMut(&mut Vec<Inline>, bool),
) {
    walk(&mut document.blocks, false, visit);
    for note in &mut document.notes {
        walk(&mut note.blocks, false, visit);
    }
    for comment in &mut document.comments {
        walk(&mut comment.blocks, false, visit);
        for reply in &mut comment.replies {
            walk(&mut reply.blocks, false, visit);
        }
    }
    for blocks in &mut document.running {
        walk(blocks, true, visit);
    }
}

fn walk(blocks: &mut [Block], running: bool, visit: &mut impl FnMut(&mut Vec<Inline>, bool)) {
    for block in blocks {
        match block {
            Block::Paragraph(paragraph) => visit(&mut paragraph.inlines, running),
            Block::Table(table) => {
                for cell in table.rows.iter_mut().flat_map(|row| &mut row.cells) {
                    walk(&mut cell.blocks, running, visit);
                }
            }
            Block::PageBreak
            | Block::ManualPageBreak
            | Block::ParityBreak(_)
            | Block::SectionEnd
            | Block::Chapter { .. }
            | Block::Math(_) => {}
        }
    }
}

fn collect_targets(inlines: &[Inline], targets: &mut HashSet<String>) {
    for inline in inlines {
        if let Inline::Link { target, inlines } = inline {
            if let Some(name) = target.strip_prefix('#') {
                targets.insert(name.to_string());
            }
            collect_targets(inlines, targets);
        }
    }
}

fn place_anchors(
    inlines: &mut Vec<Inline>,
    running: bool,
    targets: &HashSet<String>,
    placed: &mut HashSet<String>,
) {
    inlines.retain_mut(|inline| match inline {
        Inline::Anchor(name) => {
            !running && targets.contains(name.as_str()) && placed.insert(name.clone())
        }
        Inline::Link { inlines, .. } => {
            place_anchors(inlines, running, targets, placed);
            true
        }
        _ => true,
    });
}

fn unwrap_dangling(inlines: &mut Vec<Inline>, placed: &HashSet<String>) {
    let needs_unwrap = inlines
        .iter()
        .any(|inline| matches!(inline, Inline::Link { target, .. } if is_dangling(target, placed)));
    if !needs_unwrap {
        return;
    }
    let old = mem::take(inlines);
    for inline in old {
        match inline {
            Inline::Link {
                target,
                inlines: inner,
            } if is_dangling(&target, placed) => {
                inlines.extend(inner);
            }
            other => inlines.push(other),
        }
    }
}

fn is_dangling(target: &str, placed: &HashSet<String>) -> bool {
    target
        .strip_prefix('#')
        .is_some_and(|name| !placed.contains(name))
}

#[cfg(test)]
#[path = "anchors.test.rs"]
mod tests;
