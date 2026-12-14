//! Check the published policy tables against the public Rust API.

use ocomment_core::{CommentKind, Policy};
use std::collections::HashSet;

#[test]
fn library_policy_tables_match_every_comment_kind() {
    for guide in [
        include_str!("../../ocomment-core/src/lib.rs"),
        include_str!("../../../docs/library.md"),
    ] {
        let mut listed = HashSet::new();
        let table = guide
            .lines()
            .map(|line| line.trim_start_matches("//! "))
            .skip_while(|line| !line.starts_with("| Kind |"))
            .skip(2)
            .take_while(|line| line.starts_with('|'));
        for row in table {
            let cells = row.strip_prefix("| `").unwrap();
            let (kinds, decisions) = cells.split_once("` | ").unwrap();
            for name in kinds.split("`, `") {
                let kind: CommentKind = name.parse().unwrap();
                assert!(listed.insert(kind), "duplicate row for {name}");
                let expected = [Policy::Conservative, Policy::Standard, Policy::All]
                    .map(|policy| {
                        if policy.keeps(kind) {
                            "keep"
                        } else if kind.protection().reason().is_none() {
                            "remove"
                        } else if policy == Policy::All {
                            "keep unless forced"
                        } else {
                            "keep"
                        }
                    })
                    .join(" | ");
                assert_eq!(decisions, format!("{expected} |"), "{name}");
            }
        }
        assert_eq!(listed, HashSet::from(CommentKind::ALL));
    }
}
