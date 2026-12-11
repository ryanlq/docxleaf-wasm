use crate::error::Error;
use crate::error::ErrorKind;
use crate::package::Part;
use crate::xml::Element;
use crate::xml::Ns;

const BODY_LEVEL: [&str; 18] = [
    "p",
    "tbl",
    "sdt",
    "customXml",
    "ins",
    "del",
    "moveTo",
    "moveFrom",
    "smartTag",
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "proofErr",
    "permStart",
    "permEnd",
    "altChunk",
    "sectPr",
];

const OTHER_STORIES: [&str; 3] = ["hdr", "ftr", "styles"];

const CANNOT_STAND: [&str; 8] = [
    "document",
    "r",
    "tr",
    "tc",
    "txbxContent",
    "footnotes",
    "endnotes",
    "comments",
];

#[derive(Default)]
pub(super) struct MainBody<'e> {
    pub(super) elements: Vec<Element<'e>>,
    pub(super) section: Option<Element<'e>>,
}

pub(super) fn locate(part: &Part) -> Result<MainBody<'_>, Error> {
    let mut found = MainBody::default();
    for root in part.top_level() {
        match root.ns() {
            Ns::W => {}
            Ns::Ignored => continue,
            _ => return Err(refused("the main document's root is not WordprocessingML")),
        }
        if root.name() == "document" {
            found.document(root)?;
        } else {
            found.stand(root)?;
        }
    }
    Ok(found)
}

fn refused(reason: &str) -> Error {
    Error::new(ErrorKind::MissingPart, reason)
}

impl<'e> MainBody<'e> {
    fn document(&mut self, document: Element<'e>) -> Result<(), Error> {
        let mut bodies = 0usize;
        for body in document.elements().filter(|child| child.is(Ns::W, "body")) {
            bodies += 1;
            self.body(body);
        }
        if bodies == 0 {
            return Err(refused("the main document has no body"));
        }
        Ok(())
    }

    fn body(&mut self, body: Element<'e>) {
        for child in body.elements() {
            if child.is(Ns::W, "body") {
                self.body(child);
            } else if child.is(Ns::W, "sectPr") {
                self.section.get_or_insert(child);
            } else {
                self.elements.push(child);
            }
        }
    }

    fn stand(&mut self, element: Element<'e>) -> Result<(), Error> {
        let name = element.name();
        if name == "body" {
            self.body(element);
        } else if BODY_LEVEL.contains(&name) {
            if name != "sectPr" {
                self.elements.push(element);
            }
        } else if CANNOT_STAND.contains(&name) {
            return Err(refused(
                "the main document holds an element that cannot stand in a body",
            ));
        } else if !OTHER_STORIES.contains(&name) {
            for child in element.elements().filter(|child| child.ns() == Ns::W) {
                self.stand(child)?;
            }
        }
        Ok(())
    }
}
