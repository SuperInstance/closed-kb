//! Closed-world queries over facts and conjunctive rules.
//!
//! Search backtracks. A failed query names the gap.
//!
//! ```
//! use closed_kb::{parse_program, parse_query, query, Answer, Budget, Gap};
//!
//! let program = parse_program("parent(tom, bob).").unwrap();
//! let goals = parse_query("parent(tom, ann)").unwrap();
//! match query(&program, &goals, Budget::default()) {
//!     Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "parent(tom, ann)"),
//!     other => panic!("{other:?}"),
//! }
//! ```

#![forbid(unsafe_code)]

mod parse;
mod solve;

pub use parse::{parse_program, parse_query, Clause, Goal, Program, Term};
pub use solve::{query, Answer, Budget, Gap};

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(source: &str, text: &str) -> Answer {
        let program = parse_program(source).unwrap();
        let goals = parse_query(text).unwrap();
        query(&program, &goals, Budget::default())
    }

    #[test]
    fn ground_fact_succeeds_without_hardware() {
        let answer = ask("parent(tom, bob).", "parent(tom, bob)");
        assert!(matches!(answer, Answer::Yes { .. }));
    }

    #[test]
    fn missing_fact_names_the_goal() {
        let answer = ask("parent(tom, bob).", "parent(tom, ann)");
        match answer {
            Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "parent(tom, ann)"),
            other => panic!("expected no match, got {other:?}"),
        }
    }

    #[test]
    fn unknown_predicate_is_distinct() {
        let answer = ask("parent(tom, bob).", "mother(tom, ann)");
        match answer {
            Answer::No(Gap::UnknownPredicate { pred, arity }) => {
                assert_eq!(pred, "mother");
                assert_eq!(arity, 2);
            }
            other => panic!("expected unknown predicate, got {other:?}"),
        }
    }

    #[test]
    fn conjunction_backtracks_when_the_first_fact_is_a_dead_end() {
        let source = "
            parent(tom, liz).
            parent(tom, bob).
            parent(bob, ann).
            grandparent(X, Z) :- parent(X, Y), parent(Y, Z).
        ";
        let answer = ask(source, "grandparent(tom, ann)");
        assert!(matches!(answer, Answer::Yes { .. }), "{answer:?}");
    }

    #[test]
    fn fact_order_does_not_hide_the_second_parent() {
        let first = "
            parent(tom, liz).
            parent(tom, bob).
            parent(bob, ann).
            grandparent(X, Z) :- parent(X, Y), parent(Y, Z).
        ";
        let second = "
            parent(tom, bob).
            parent(tom, liz).
            parent(bob, ann).
            grandparent(X, Z) :- parent(X, Y), parent(Y, Z).
        ";
        assert!(matches!(ask(first, "grandparent(tom, ann)"), Answer::Yes { .. }));
        assert!(matches!(ask(second, "grandparent(tom, ann)"), Answer::Yes { .. }));
    }

    #[test]
    fn comparison_needs_ground_integers() {
        let answer = ask("depth_mm(nmea1, 1500).", "depth_mm(nmea1, D), lt(D, 2000)");
        match answer {
            Answer::Yes { bindings } => assert_eq!(bindings.get("D"), Some(&Term::Int(1500))),
            other => panic!("expected binding, got {other:?}"),
        }
    }

    #[test]
    fn failed_comparison_names_the_comparison() {
        let answer = ask("depth_mm(nmea1, 8000).", "depth_mm(nmea1, D), lt(D, 2000)");
        match answer {
            Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "lt(8000, 2000)"),
            other => panic!("expected comparison gap, got {other:?}"),
        }
    }

    #[test]
    fn nested_rule_gap_does_not_reuse_an_outer_variable() {
        let source = "
            fix_quality(nmea1, 0).
            depth_mm(nmea2, 8000).
            usable_fix(S) :- fix_quality(S, Q), ge(Q, 1).
            safe_pair(Fix, Depth) :- usable_fix(Fix), depth_mm(Depth, D), ge(D, 2000).
        ";
        let answer = ask(source, "safe_pair(nmea1, nmea2)");
        match answer {
            Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "ge(0, 1)"),
            other => panic!("expected quality gap, got {other:?}"),
        }
    }
}
