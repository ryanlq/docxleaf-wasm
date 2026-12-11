use std::process::ExitCode;

use docxleaf::ErrorKind;
use docxleaf::Limits;
use docxleaf::Options;

fn main() -> ExitCode {
    let mut embed_images = false;
    let mut path = None;
    for argument in std::env::args().skip(1) {
        if argument == "--embed-images" {
            embed_images = true;
        } else {
            path = Some(argument);
        }
    }
    let Some(path) = path else {
        eprintln!("usage: upload [--embed-images] <file.docx>");
        return ExitCode::from(2);
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("{path}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut limits = Limits::default();
    limits.max_part_bytes = 32 * 1024 * 1024;
    limits.max_total_bytes = 64 * 1024 * 1024;
    limits.max_tree_bytes = 128 * 1024 * 1024;
    let options = Options::default().limits(limits).embed_images(embed_images);
    match docxleaf::to_markdown_with(&bytes, &options) {
        Ok(markdown) => {
            print!("{markdown}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            let reason = match error.kind() {
                ErrorKind::CompoundFile => {
                    "it is password-protected, from Word 95 or earlier, or damaged"
                }
                ErrorKind::NotZip | ErrorKind::BadZip => "it is not a readable DOCX file",
                ErrorKind::MissingPart | ErrorKind::BadXml => "its contents are damaged",
                ErrorKind::LimitExceeded => "it is larger than this service accepts",
                _ => "it could not be read",
            };
            eprintln!("{path}: rejected because {reason} ({error})");
            ExitCode::FAILURE
        }
    }
}
