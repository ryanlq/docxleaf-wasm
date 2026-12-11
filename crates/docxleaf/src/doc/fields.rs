use super::u32_at;

const BEGIN: u8 = 0x13;
const CHARACTER: u8 = 0x1F;
const ENTRY: usize = 2;
const KINDS: [(u8, &str); 7] = [
    (0x03, "REF"),
    (0x1A, "NUMPAGES"),
    (0x21, "PAGE"),
    (0x25, "PAGEREF"),
    (0x42, "SECTIONPAGES"),
    (0x48, "NOTEREF"),
    (0x58, "HYPERLINK"),
];

#[derive(Default)]
pub(super) struct FieldKinds {
    begins: Vec<(u32, &'static str)>,
}

impl FieldKinds {
    pub(super) fn read(table: &[u8], stories: &[((u32, u32), u32)]) -> Self {
        let mut begins = Vec::new();
        for (plc, start) in stories {
            let plc = super::slice(table, *plc).unwrap_or_default();
            let count = plc.len().saturating_sub(4) / (4 + ENTRY);
            let data = (count + 1) * 4;
            for index in 0..count {
                #[cfg(test)]
                super::worked(1);
                let (Some(cp), Some(entry)) = (
                    u32_at(plc, index * 4),
                    plc.get(data + index * ENTRY..data + (index + 1) * ENTRY),
                ) else {
                    break;
                };
                if entry[0] & CHARACTER != BEGIN {
                    continue;
                }
                if let Some((_, name)) = KINDS.iter().find(|(kind, _)| *kind == entry[1]) {
                    begins.push((start.saturating_add(cp), *name));
                }
            }
        }
        begins.sort_by_key(|(cp, _)| *cp);
        begins.dedup_by_key(|(cp, _)| *cp);
        Self { begins }
    }

    pub(super) fn kind_at(&self, cp: u32) -> Option<&'static str> {
        let index = self.begins.binary_search_by_key(&cp, |(at, _)| *at).ok()?;
        Some(self.begins[index].1)
    }
}
