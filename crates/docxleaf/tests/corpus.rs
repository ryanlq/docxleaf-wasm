use std::fs;
use std::path::Path;
use std::path::PathBuf;

fn corpus_files() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut files = Vec::new();
    for source in fs::read_dir(&root).unwrap() {
        let source = source.unwrap().path();
        if !source.is_dir() {
            continue;
        }
        for file in fs::read_dir(&source).unwrap() {
            let file = file.unwrap().path();
            if file
                .extension()
                .is_some_and(|extension| extension == "docx" || extension == "doc")
            {
                files.push(file);
            }
        }
    }
    files.sort();
    files
}

fn outcome(path: &Path) -> String {
    let bytes = fs::read(path).unwrap();
    match docxleaf::to_markdown(&bytes) {
        Ok(markdown) => markdown,
        Err(error) => format!("{:?}\n", error.kind()),
    }
}

fn expected(path: &Path) -> Option<String> {
    let markdown = path.with_extension("md");
    let error = path.with_extension("error");
    fs::read_to_string(&markdown)
        .or_else(|_| fs::read_to_string(&error))
        .ok()
}

#[test]
fn every_file_of_the_reference_corpus_reads_as_recorded() {
    let files = corpus_files();
    assert!(files.len() >= 50);
    let mismatches: Vec<String> = files
        .iter()
        .filter(|path| expected(path).as_deref() != Some(outcome(path).as_str()))
        .map(|path| path.display().to_string())
        .collect();

    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn every_file_of_the_reference_corpus_has_one_expected_outcome() {
    for path in corpus_files() {
        let recorded = [path.with_extension("md"), path.with_extension("error")]
            .iter()
            .filter(|expected| expected.exists())
            .count();

        assert_eq!(recorded, 1, "{}", path.display());
    }
}
