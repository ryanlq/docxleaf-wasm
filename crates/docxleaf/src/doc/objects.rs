use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashSet;

use crate::cfb::Compound;
use crate::math;

const POOL: &str = "ObjectPool";
const EQUATION: &str = "Equation Native";
const PREVIEW: &str = "\u{3}META";
const METAFILE_PICTURE: usize = 8;

pub(super) struct Objects<'c> {
    compound: &'c Compound<'c>,
    budget: Cell<usize>,
    max_depth: usize,
    shown: RefCell<HashSet<u32>>,
}

impl<'c> Objects<'c> {
    pub(super) fn new(compound: &'c Compound<'c>, budget: usize, max_depth: usize) -> Self {
        Self {
            compound,
            budget: Cell::new(budget),
            max_depth,
            shown: RefCell::new(HashSet::new()),
        }
    }

    pub(super) fn is_equation(&self, id: u32) -> bool {
        self.native(id).is_some()
    }

    pub(super) fn equation(&self, id: u32) -> Option<String> {
        if !self.shown.borrow_mut().insert(id) {
            return None;
        }
        let index = self.native(id)?;
        let size = usize::try_from(self.compound.size(index)?).ok()?;
        let budget = self.budget.get().checked_sub(size)?;
        self.budget.set(budget);
        let native = self.compound.read(index, size)?;
        math::equation(&native, self.max_depth)
    }

    fn native(&self, id: u32) -> Option<usize> {
        self.compound.find(&[POOL, &format!("_{id}"), EQUATION])
    }

    pub(super) fn preview(&self, id: u32, limit: usize) -> Option<Vec<u8>> {
        let storage = format!("_{id}");
        let index = self.compound.find(&[POOL, &storage, PREVIEW])?;
        let size = usize::try_from(self.compound.size(index)?).ok()?;
        if size > limit {
            return None;
        }
        let metafile = self.compound.read(index, size)?;
        Some(metafile.get(METAFILE_PICTURE..)?.to_vec())
    }
}
