//! The case library is complete (WP-46a, docs/plan/wp-46-case-library.md §4): every catalogue
//! member drawn from a frozen enum has a case, every other member has a case or a reason in
//! `cases/uncovered.toml`, and every `covers` tag is a member. Running the cases is `make cases`.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use artha_api::cases::catalogue;
use artha_api::cases::file::load_dir;
use std::path::PathBuf;

fn library() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../cases")
}

#[test]
fn every_catalogue_member_has_a_case_or_a_reason() {
    let dir = library();
    let entries = load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.message));
    let excuses = catalogue::load_excuses(&dir).unwrap();
    let c = catalogue::check_with(entries.iter().map(|e| &e.case), &excuses);
    assert!(
        c.unknown.is_empty(),
        "covers tags that are not members: {:?}",
        c.unknown
    );
    assert!(
        c.bad_excuses.is_empty(),
        "excuses that are not allowed: {:?}",
        c.bad_excuses
    );
    assert!(
        c.uncovered.is_empty(),
        "members with no case and no reason: {:?}",
        c.uncovered
    );
    for e in &c.excused {
        assert!(
            !catalogue::is_enum_member(&e.member),
            "{} is an enum member",
            e.member
        );
    }
}

#[test]
fn every_enum_member_has_a_case() {
    let dir = library();
    let entries = load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.message));
    let plain = catalogue::check(entries.iter().map(|e| &e.case));
    let missing: Vec<&String> = plain
        .uncovered
        .iter()
        .filter(|t| catalogue::is_enum_member(t))
        .collect();
    assert!(missing.is_empty(), "enum members with no case: {missing:?}");
}

/// GitHub-style heading slug of the heading's text (links reduced to their text): lower case,
/// punctuation dropped, spaces to hyphens.
fn slug(heading: &str) -> String {
    let mut text = String::new();
    let mut rest = heading;
    while let Some(i) = rest.find("](") {
        text.push_str(&rest[..i]);
        rest = rest[i..].find(')').map_or("", |j| &rest[i + j + 1..]);
    }
    text.push_str(rest);
    text.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_' || *c == ' ')
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

#[test]
fn every_shows_link_names_an_existing_page_and_heading() {
    let dir = library();
    let root = dir.join("..");
    let entries = load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.message));
    let mut bad = Vec::new();
    for e in &entries {
        let shows = &e.case.shows;
        let (page, anchor) = shows
            .split_once('#')
            .map_or((shows.as_str(), None), |(p, a)| (p, Some(a)));
        let Ok(text) = std::fs::read_to_string(root.join(page)) else {
            bad.push(format!("{}: no page {page}", e.case.id));
            continue;
        };
        if let Some(a) = anchor {
            let mut in_code = false;
            let found = text.lines().any(|l| {
                if l.starts_with("```") {
                    in_code = !in_code;
                }
                !in_code
                    && l.starts_with('#')
                    && slug(l.trim_start_matches('#').replace('`', "").as_str()) == a
            });
            if !found {
                bad.push(format!("{}: no heading #{a} in {page}", e.case.id));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "shows links that do not resolve:\n{}",
        bad.join("\n")
    );
}

#[test]
fn slugs_follow_the_heading_rules() {
    assert_eq!(slug("5. Risk gate"), "5-risk-gate");
    assert_eq!(
        slug("4.1 orb_long — opening range breakout (Open)"),
        "41-orb_long--opening-range-breakout-open"
    );
    assert_eq!(
        slug("4.1 Drift scale and the null market (WP-44, [ADR 017](adr/README.md))"),
        "41-drift-scale-and-the-null-market-wp-44-adr-017"
    );
}
