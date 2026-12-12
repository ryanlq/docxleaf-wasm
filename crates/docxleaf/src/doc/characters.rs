use crate::model::TextStyle;
use crate::model::Vertical;

use super::properties::Sprms;
use super::properties::pages;
use super::u16_at;
use super::u32_at;

const FKP: usize = 512;
const DELETED: u16 = 0x0800;
const BOLD: u16 = 0x0835;
const ITALIC: u16 = 0x0836;
const STRIKE: u16 = 0x0837;
const SMALL_CAPS: u16 = 0x083A;
const CAPS: u16 = 0x083B;
const HIDDEN: u16 = 0x083C;
const DOUBLE_STRIKE: u16 = 0x2A53;
const UNDERLINE: u16 = 0x2A3E;
const POSITION: u16 = 0x2A48;
const HIGHLIGHT: u16 = 0x2A0C;
const STYLE: u16 = 0x4A30;
const PICTURE: u16 = 0x6A03;
const SYMBOL: u16 = 0x6A09;
const SPECIAL: u16 = 0x0855;
const OBJECT: u16 = 0x080A;
const SAME_AS_STYLE: u8 = 0x80;
const OPPOSITE_OF_STYLE: u8 = 0x81;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Look {
    bold: bool,
    italic: bool,
    strike: bool,
    underline: bool,
    highlight: bool,
    caps: bool,
    small_caps: bool,
    hidden: bool,
    deleted: bool,
    vertical: Vertical,
    picture: Option<u32>,
    special: bool,
    object: bool,
    symbol: Option<(u16, u16)>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Toggle {
    #[default]
    Keep,
    Off,
    On,
    Flip,
}

impl Toggle {
    fn read(value: u8) -> Self {
        match value {
            0 => Self::Off,
            SAME_AS_STYLE => Self::Keep,
            OPPOSITE_OF_STYLE => Self::Flip,
            _ => Self::On,
        }
    }

    fn then(self, later: Self) -> Self {
        match (self, later) {
            (earlier, Self::Keep) => earlier,
            (Self::Keep, Self::Flip) => Self::Flip,
            (Self::Flip, Self::Flip) => Self::Keep,
            (Self::Off, Self::Flip) => Self::On,
            (Self::On, Self::Flip) => Self::Off,
            (_, set) => set,
        }
    }

    fn over(self, value: bool) -> bool {
        match self {
            Self::Keep => value,
            Self::Off => false,
            Self::On => true,
            Self::Flip => !value,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Change {
    bold: Toggle,
    italic: Toggle,
    strike: Toggle,
    small_caps: Toggle,
    caps: Toggle,
    hidden: Toggle,
    deleted: Option<bool>,
    underline: Option<bool>,
    highlight: Option<bool>,
    vertical: Option<Vertical>,
    picture: Option<u32>,
    special: Option<bool>,
    object: Option<bool>,
    symbol: Option<(u16, u16)>,
}

pub(super) fn is_character_fact(code: u16) -> bool {
    matches!(
        code,
        BOLD | ITALIC
            | STRIKE
            | DOUBLE_STRIKE
            | SMALL_CAPS
            | CAPS
            | HIDDEN
            | DELETED
            | UNDERLINE
            | HIGHLIGHT
            | PICTURE
            | SPECIAL
            | OBJECT
            | SYMBOL
            | POSITION
            | STYLE
    )
}

impl Change {
    pub(super) fn read(sprms: &[u8]) -> Self {
        let mut change = Self::default();
        for (code, operand) in Sprms::new(sprms) {
            #[cfg(test)]
            super::worked(1);
            let Some(value) = operand.first().copied() else {
                continue;
            };
            match code {
                BOLD => change.bold = Toggle::read(value),
                ITALIC => change.italic = Toggle::read(value),
                STRIKE | DOUBLE_STRIKE => change.strike = Toggle::read(value),
                SMALL_CAPS => change.small_caps = Toggle::read(value),
                CAPS => change.caps = Toggle::read(value),
                HIDDEN => change.hidden = Toggle::read(value),
                DELETED => change.deleted = Some(value != 0),
                UNDERLINE => change.underline = Some(value != 0),
                HIGHLIGHT => change.highlight = Some(value != 0),
                PICTURE => change.picture = u32_at(operand, 0).or(change.picture),
                SPECIAL => change.special = Some(value != 0),
                OBJECT => change.object = Some(value != 0),
                SYMBOL => {
                    change.symbol = u16_at(operand, 0).zip(u16_at(operand, 2)).or(change.symbol);
                }
                POSITION => {
                    change.vertical = Some(match value {
                        1 => Vertical::Superscript,
                        2 => Vertical::Subscript,
                        _ => Vertical::Baseline,
                    });
                }
                _ => {}
            }
        }
        change
    }

    fn own_emphasis(self, look: Look) -> Look {
        Look {
            bold: self.bold != Toggle::Keep && look.bold,
            italic: self.italic != Toggle::Keep && look.italic,
            strike: self.strike != Toggle::Keep && look.strike,
            underline: self.underline.is_some() && look.underline,
            highlight: self.highlight.is_some() && look.highlight,
            ..look
        }
    }

    pub(super) fn then(self, later: Self) -> Self {
        Self {
            bold: self.bold.then(later.bold),
            italic: self.italic.then(later.italic),
            strike: self.strike.then(later.strike),
            small_caps: self.small_caps.then(later.small_caps),
            caps: self.caps.then(later.caps),
            hidden: self.hidden.then(later.hidden),
            deleted: later.deleted.or(self.deleted),
            underline: later.underline.or(self.underline),
            highlight: later.highlight.or(self.highlight),
            vertical: later.vertical.or(self.vertical),
            picture: later.picture.or(self.picture),
            special: later.special.or(self.special),
            object: later.object.or(self.object),
            symbol: later.symbol.or(self.symbol),
        }
    }

    pub(super) fn over(self, look: Look) -> Look {
        Look {
            bold: self.bold.over(look.bold),
            italic: self.italic.over(look.italic),
            strike: self.strike.over(look.strike),
            small_caps: self.small_caps.over(look.small_caps),
            caps: self.caps.over(look.caps),
            hidden: self.hidden.over(look.hidden),
            deleted: self.deleted.unwrap_or(look.deleted),
            underline: self.underline.unwrap_or(look.underline),
            highlight: self.highlight.unwrap_or(look.highlight),
            vertical: self.vertical.unwrap_or(look.vertical),
            picture: self.picture.or(look.picture),
            special: self.special.unwrap_or(look.special),
            object: self.object.unwrap_or(look.object),
            symbol: self.symbol.or(look.symbol),
        }
    }
}

impl Look {
    pub(super) fn shown(&self) -> bool {
        !self.hidden && !self.deleted
    }

    pub(super) fn picture(&self) -> Option<u32> {
        self.picture.filter(|_| self.special && !self.object)
    }

    pub(super) fn object(&self) -> Option<u32> {
        self.picture.filter(|_| self.special && self.object)
    }

    pub(super) fn symbol(&self) -> Option<(u16, u16)> {
        self.symbol
    }

    pub(super) fn caps(&self) -> bool {
        self.caps
    }

    pub(super) fn text_style(&self) -> TextStyle {
        TextStyle {
            bold: self.bold,
            italic: self.italic,
            strike: self.strike,
            underline: self.underline,
            highlight: self.highlight,
            vertical: self.vertical,
            caps: false,
            small_caps: self.small_caps && !self.caps,
            code: false,
            ..Default::default()
        }
    }
}

struct Run<'w> {
    start: u32,
    end: u32,
    sprms: &'w [u8],
}

#[derive(Default)]
pub(super) struct Characters<'w> {
    runs: Vec<Run<'w>>,
}

impl<'w> Characters<'w> {
    pub(super) fn read(word: &'w [u8], table: &[u8], plc: (u32, u32)) -> Self {
        let mut runs = Vec::new();
        for fkp in pages(word, table, plc) {
            let crun = usize::from(fkp[FKP - 1]);
            for index in 0..crun {
                #[cfg(test)]
                super::worked(1);
                let (Some(start), Some(end)) =
                    (u32_at(fkp, index * 4), u32_at(fkp, (index + 1) * 4))
                else {
                    break;
                };
                let Some(offset) = fkp
                    .get((crun + 1) * 4 + index)
                    .map(|at| usize::from(*at) * 2)
                else {
                    break;
                };
                if start >= end {
                    continue;
                }
                let sprms = fkp
                    .get(offset)
                    .filter(|_| offset > 0)
                    .and_then(|size| fkp.get(offset + 1..offset + 1 + usize::from(*size)))
                    .unwrap_or_default();
                runs.push(Run { start, end, sprms });
            }
        }
        runs.sort_by_key(|run| run.start);
        Self { runs }
    }

    pub(super) fn index_at(&self, position: u32) -> Option<usize> {
        let index = self.runs.partition_point(|run| run.end <= position);
        self.runs
            .get(index)
            .filter(|run| run.start <= position)
            .map(|_| index)
    }

    pub(super) fn look(
        &self,
        index: Option<usize>,
        modifier: &[u8],
        paragraph: Look,
        styles: &impl Fn(u16) -> Change,
        role_shows_emphasis: bool,
    ) -> Look {
        let sprms = index
            .and_then(|index| self.runs.get(index))
            .map_or(&[][..], |run| run.sprms);
        let character = Sprms::new(sprms)
            .chain(Sprms::new(modifier))
            .filter(|(code, _)| *code == STYLE)
            .filter_map(|(_, operand)| u16_at(operand, 0))
            .last();
        let change = character
            .map(styles)
            .unwrap_or_default()
            .then(Change::read(sprms))
            .then(Change::read(modifier));
        let look = change.over(paragraph);
        if role_shows_emphasis {
            change.own_emphasis(look)
        } else {
            look
        }
    }
}
