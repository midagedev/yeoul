//! Every deliberate difference is still one, and `docs/differences.md` has it.

use differential::cases::{CASES, document};

#[test]
fn each_case_differs() {
    for case in CASES {
        let (ours, theirs) = case.run();
        assert!(
            ours.difference(&theirs).is_some(),
            "{}. {}: the same now",
            case.number,
            case.title
        );
    }
}

#[test]
fn the_document_is_up_to_date() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/differences.md");
    let file = std::fs::read_to_string(path).expect("docs/differences.md");
    assert!(
        file == document(),
        "run: cargo run -p differential --bin document > docs/differences.md"
    );
}
