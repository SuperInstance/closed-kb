//! Closed-world queries over facts and conjunctive rules.
//!
//! Search backtracks. A failed query names the gap.
//! `query` returns the first binding set. `query_all` enumerates distinct answers.
//! Builtins are ground comparisons and checked `add/3` and `sub/3`.
//! A clause head may not use a reserved builtin name and arity.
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
pub use solve::{query, query_all, AllAnswers, Answer, Budget, Gap};

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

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
        assert!(matches!(
            ask(first, "grandparent(tom, ann)"),
            Answer::Yes { .. }
        ));
        assert!(matches!(
            ask(second, "grandparent(tom, ann)"),
            Answer::Yes { .. }
        ));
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

    fn ask_all(source: &str, text: &str, limit: usize) -> AllAnswers {
        let program = parse_program(source).unwrap();
        let goals = parse_query(text).unwrap();
        query_all(&program, &goals, Budget::default(), limit)
    }

    fn child_name(bindings: &BTreeMap<String, Term>) -> &str {
        match bindings.get("Child") {
            Some(Term::Atom(name)) => name,
            other => panic!("expected Child atom, got {other:?}"),
        }
    }

    #[test]
    fn query_all_returns_both_children_in_search_order() {
        let source = "
            parent(tom, liz).
            parent(tom, bob).
        ";
        match ask_all(source, "parent(tom, Child)", 8) {
            AllAnswers::Complete { bindings } => {
                assert_eq!(bindings.len(), 2);
                assert_eq!(child_name(&bindings[0]), "liz");
                assert_eq!(child_name(&bindings[1]), "bob");
            }
            other => panic!("expected both children, got {other:?}"),
        }
        match ask(source, "parent(tom, Child)") {
            Answer::Yes { bindings } => assert_eq!(child_name(&bindings), "liz"),
            other => panic!("query must keep the first answer, got {other:?}"),
        }
    }

    #[test]
    fn query_all_limit_of_one_reports_cutoff() {
        let source = "
            parent(tom, liz).
            parent(tom, bob).
        ";
        match ask_all(source, "parent(tom, Child)", 1) {
            AllAnswers::LimitReached { bindings } => {
                assert_eq!(bindings.len(), 1);
                assert_eq!(child_name(&bindings[0]), "liz");
            }
            other => panic!("expected limit cutoff, got {other:?}"),
        }
    }

    #[test]
    fn query_all_limit_equal_to_answer_count_is_complete() {
        let source = "
            parent(tom, liz).
            parent(tom, bob).
        ";
        match ask_all(source, "parent(tom, Child)", 2) {
            AllAnswers::Complete { bindings } => assert_eq!(bindings.len(), 2),
            other => panic!("expected a finished pair, got {other:?}"),
        }
    }

    #[test]
    fn query_all_collapses_duplicate_binding_sets() {
        let source = "
            parent(tom, bob).
            parent(tom, bob).
        ";
        match ask_all(source, "parent(tom, Child)", 8) {
            AllAnswers::Complete { bindings } => {
                assert_eq!(bindings.len(), 1);
                assert_eq!(child_name(&bindings[0]), "bob");
            }
            other => panic!("expected one distinct child, got {other:?}"),
        }
    }

    #[test]
    fn query_all_empty_finished_search_names_the_gap() {
        match ask_all("parent(tom, bob).", "parent(tom, ann)", 8) {
            AllAnswers::No(Gap::NoMatch { goal }) => assert_eq!(goal, "parent(tom, ann)"),
            other => panic!("expected no match, got {other:?}"),
        }
    }

    #[test]
    fn query_all_budget_is_not_a_finished_empty_result() {
        let program = parse_program("loop(X) :- loop(X).").unwrap();
        let goals = parse_query("loop(a)").unwrap();
        let answer = query_all(
            &program,
            &goals,
            Budget {
                steps: 50,
                depth: 8,
            },
            8,
        );
        assert_eq!(answer, AllAnswers::No(Gap::Budget));
    }

    #[test]
    fn query_all_budget_after_a_partial_list_is_not_complete() {
        let source = "
            ok(a).
            ok(b) :- loop(a).
            loop(X) :- loop(X).
        ";
        let program = parse_program(source).unwrap();
        let goals = parse_query("ok(X)").unwrap();
        let answer = query_all(
            &program,
            &goals,
            Budget {
                steps: 20,
                depth: 8,
            },
            8,
        );
        assert_eq!(answer, AllAnswers::No(Gap::Budget));
    }

    #[test]
    fn add_binds_the_checked_sum() {
        let answer = ask("", "add(1500, 1500, D)");
        match answer {
            Answer::Yes { bindings } => assert_eq!(bindings.get("D"), Some(&Term::Int(3000))),
            other => panic!("expected sum, got {other:?}"),
        }
    }

    #[test]
    fn unbound_addend_fails_and_names_the_goal() {
        let answer = ask("", "add(1500, Off, D)");
        match answer {
            Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "add(1500, Off, D)"),
            other => panic!("expected unbound addend gap, got {other:?}"),
        }
    }

    #[test]
    fn sub_accepts_a_negative_subtrahend() {
        let answer = ask("", "sub(8000, -1200, D)");
        match answer {
            Answer::Yes { bindings } => assert_eq!(bindings.get("D"), Some(&Term::Int(9200))),
            other => panic!("expected difference, got {other:?}"),
        }
    }

    #[test]
    fn add_overflow_is_a_failed_goal() {
        let answer = ask("", "add(9223372036854775807, 1, D)");
        match answer {
            Answer::No(Gap::NoMatch { goal }) => {
                assert_eq!(goal, "add(9223372036854775807, 1, D)")
            }
            other => panic!("expected overflow failure, got {other:?}"),
        }
    }

    #[test]
    fn reserved_head_is_rejected() {
        let err = parse_program("lt(1, 2).").unwrap_err();
        assert!(err.contains("lt/2"), "{err}");
        let err = parse_program("add(1, 2, 3).").unwrap_err();
        assert!(err.contains("add/3"), "{err}");
        assert!(parse_program("lt(1, 2, 3).").is_ok());
    }

    #[test]
    fn syntax_error_names_a_line() {
        let err = parse_program("parent(tom, bob)").unwrap_err();
        assert!(err.contains("line 1"), "{err}");
        let err = parse_program("parent(tom, bob).\nparent(tom, ann)").unwrap_err();
        assert!(err.contains("line 2"), "{err}");
        let err = parse_program("% comment\nparent(tom, bob).\nparent(tom, 'x).").unwrap_err();
        assert!(err.contains("line 3"), "{err}");
        assert!(parse_program("parent(tom, bob).").is_ok());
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
