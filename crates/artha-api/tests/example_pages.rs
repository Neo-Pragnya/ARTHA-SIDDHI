//! The example pages match the case library (WP-46b, docs/plan/wp-46-case-library.md §5): every
//! case has exactly one generated block on its group's page, every block and chart names a case
//! that exists, and the catalogue lists every case. This runs no case, so it is cheap enough for
//! `make check`; that the numbers in the blocks are current is `make case-docs-check` (part of
//! `make cases`), which reruns every case and compares the pages byte for byte.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use artha_api::cases::file::load_dir;
use std::collections::BTreeSet;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ids() -> BTreeSet<String> {
    load_dir(&root().join("cases"))
        .unwrap_or_else(|e| panic!("{}", e.message))
        .into_iter()
        .map(|e| e.case.id)
        .collect()
}

/// The ids named by `<!-- case:<id> begin -->` markers in a page, in order.
fn blocks(page: &str) -> Vec<String> {
    page.match_indices("<!-- case:")
        .filter_map(|(i, _)| {
            let rest = &page[i + "<!-- case:".len()..];
            let (id, tail) = rest.split_once(' ')?;
            tail.starts_with("begin -->").then(|| id.to_owned())
        })
        .collect()
}

#[test]
fn every_case_has_one_block_on_its_group_page() {
    let examples = root().join("docs/examples");
    assert!(
        examples.join("README.md").exists(),
        "docs/examples/README.md (the introduction) is missing"
    );
    for id in ids() {
        let group = id.split('.').next().unwrap();
        let path = examples.join(format!("{group}.md"));
        let page = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("{} is missing; run make case-docs", path.display()));
        let begins = page.matches(&format!("<!-- case:{id} begin -->")).count();
        let ends = page.matches(&format!("<!-- case:{id} end -->")).count();
        assert_eq!(
            (begins, ends),
            (1, 1),
            "{id}: expected one block on {group}.md; run make case-docs"
        );
    }
}

#[test]
fn every_block_and_chart_names_an_existing_case() {
    let ids = ids();
    let examples = root().join("docs/examples");
    for entry in std::fs::read_dir(&examples).unwrap() {
        let path = entry.unwrap().path();
        // README.md is hand-written and quotes the marker syntax itself.
        if path.extension().and_then(|e| e.to_str()) != Some("md")
            || path.file_name().and_then(|n| n.to_str()) == Some("README.md")
        {
            continue;
        }
        let page = std::fs::read_to_string(&path).unwrap();
        let stem = path.file_stem().unwrap().to_str().unwrap().to_owned();
        for id in blocks(&page) {
            assert!(
                ids.contains(&id),
                "{}: block of unknown case {id}",
                path.display()
            );
            assert!(
                id.starts_with(&format!("{stem}.")),
                "{}: block of {id} belongs on another page",
                path.display()
            );
        }
    }
    let charts = root().join("docs/assets/cases");
    if let Ok(rd) = std::fs::read_dir(&charts) {
        for entry in rd {
            let name = entry.unwrap().file_name().into_string().unwrap();
            let id = name.strip_suffix(".svg").unwrap_or(&name);
            assert!(ids.contains(id), "docs/assets/cases/{name}: no case {id}");
        }
    }
}

#[test]
fn the_catalogue_lists_every_case() {
    let catalogue = std::fs::read_to_string(root().join("docs/examples/catalogue.md"))
        .expect("docs/examples/catalogue.md is missing; run make case-docs");
    for id in ids() {
        assert!(
            catalogue.contains(&format!("[`{id}`]")),
            "{id} is not in the catalogue; run make case-docs"
        );
    }
}
