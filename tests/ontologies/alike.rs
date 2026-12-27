//! Anonymous individuals that are hard to tell apart, or cannot be.

use {
    crate::support::{Document, labels, size, sorter},
    owl_canonical_form::{Budget, OrderingError, OrderingLimits},
    std::fmt::Write as _,
};

/// Two chains that are the same for many steps. Whatever says that the ends
/// differ, also tells all the others apart.
fn chains(length: usize, ends: [&str; 2]) -> String {
    let mut axioms = String::new();
    for (chain, end) in ["a", "b"].into_iter().zip(ends) {
        for step in 1..length {
            let (from, to) = (step - 1, step);
            // Both ways, so that every individual is in a cycle.
            for (from, to) in [(from, to), (to, from)] {
                let _ = writeln!(
                    axioms,
                    "ObjectPropertyAssertion(ex:p _:{chain}{from} _:{chain}{to})"
                );
            }
        }
        axioms += &end.replace("END", &format!("_:{chain}{}", length - 1));
        let _ = writeln!(axioms, "\nObjectPropertyAssertion(ex:q _:hub _:{chain}0)");
    }
    axioms
}

#[tokio::test]
async fn individuals_that_differ_far_away_are_told_apart() {
    // What tells the ends apart is said by them, or about them.
    let ends = [
        ["ClassAssertion(ex:A END)", "ClassAssertion(ex:B END)"],
        [
            "ObjectPropertyAssertion(ex:r ex:i END)",
            "ObjectPropertyAssertion(ex:r ex:j END)",
        ],
        [
            "SubClassOf(ex:A ObjectHasValue(ex:r END))",
            "SubClassOf(ex:B ObjectHasValue(ex:r END))",
        ],
    ];
    for ends in ends {
        let swapped = [ends[1], ends[0]];
        let one = Document::axioms(&chains(12, ends)).await.order().await;
        let other = Document::axioms(&chains(12, swapped)).await.order().await;
        let text = one.text().await;
        assert_eq!(other.text().await, text);
        assert_eq!(labels(&text).len(), 25);
    }
}

/// With too little work allowed, this is an error. It is not a guess, which
/// would follow the source.
#[tokio::test]
async fn a_search_that_stops_early_is_an_error() {
    let ends = [
        "ObjectPropertyAssertion(ex:r ex:i END)",
        "ObjectPropertyAssertion(ex:r ex:j END)",
    ];
    let document = Document::axioms(&chains(12, ends)).await;
    let expected = document.order().await.text().await;
    let mut refused = 0;
    for shift in 8..24 {
        let limits = OrderingLimits::default().with_label_work(size(1 << shift));
        match document.try_order(&sorter(64 << 20), limits).await {
            Ok(ordered) => assert_eq!(ordered.text().await, expected),
            Err(error) => {
                assert!(error.is_budget());
                let OrderingError::Budget(Budget::LabelWork { individual, limit }) = error else {
                    panic!("{error}");
                };
                assert_eq!(limit, 1 << shift);
                assert_eq!(individual.scope().as_str(), "urn:document");
                refused += 1;
            }
        }
    }
    assert!((1..16).contains(&refused), "{refused}");
}

/// Very many individuals that nothing tells apart are no problem, as long as
/// only one kind of thing is said about all of them.
#[tokio::test]
async fn a_large_set_of_equal_individuals_takes_no_time() {
    let individuals: Vec<_> = (0..500).map(|n| format!("_:i{n}")).collect();
    let individuals = individuals.join(" ");
    let axioms = format!(
        "DifferentIndividuals({individuals})\n\
         DifferentIndividuals(Annotation(rdfs:label \"2\") {individuals})"
    );
    let text = Document::axioms(&axioms).await.order().await.text().await;
    assert_eq!(labels(&text).len(), 500);
}

/// Nor are those that one individual refers to, whatever is said about the
/// assertions.
#[tokio::test]
async fn many_equal_values_take_no_time() {
    let mut axioms = String::new();
    for value in 0..300 {
        let _ = writeln!(axioms, "ObjectPropertyAssertion(ex:p _:x _:v{value})");
        if value % 2 == 0 {
            let _ = writeln!(
                axioms,
                "ObjectPropertyAssertion(ObjectInverseOf(ex:p) _:v{value} _:x)\n\
                 ObjectPropertyAssertion(Annotation(rdfs:label \"1\") ex:p _:x _:v{value})"
            );
        }
    }
    let text = Document::axioms(&axioms).await.order().await.text().await;
    assert_eq!(labels(&text).len(), 301);
}

/// Fourteen individuals that all refer to each other. Every permutation gives
/// the same axioms, and the search has to try them.
#[tokio::test]
async fn a_symmetric_group_that_is_too_large_is_an_error() {
    let mut axioms = String::new();
    for (one, other) in (0..14).flat_map(|one| (0..14).map(move |other| (one, other))) {
        if one != other {
            let _ = writeln!(axioms, "ObjectPropertyAssertion(ex:p _:i{one} _:i{other})");
        }
    }
    let document = Document::axioms(&axioms).await;
    let limits = OrderingLimits::default().with_label_work(size(16 << 20));
    let result = document.try_order(&sorter(64 << 20), limits).await;
    let error = result.err().expect("too much work");
    assert!(matches!(
        error,
        OrderingError::Budget(Budget::LabelWork { .. })
    ));
}

#[tokio::test]
async fn a_connected_group_that_is_too_large_is_an_error() {
    let ends = ["ClassAssertion(ex:A END)", "ClassAssertion(ex:B END)"];
    let document = Document::axioms(&chains(12, ends)).await;
    let limits = OrderingLimits::default().with_connected_bytes(size(2000));
    let result = document.try_order(&sorter(64 << 20), limits).await;
    let error = result.err().expect("too many bytes");
    assert!(error.is_budget());
    let OrderingError::Budget(Budget::ConnectedBytes { individual, limit }) = error else {
        panic!("{error}")
    };
    assert_eq!(limit, 2000);
    assert_eq!(individual.scope().as_str(), "urn:document");
}
