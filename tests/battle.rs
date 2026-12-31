use closed_kb::{
    parse_program, parse_query, query, query_all, AllAnswers, Answer, Budget, Gap, Term,
};

fn ask(source: &str, text: &str) -> Answer {
    let program = parse_program(source).expect(source);
    let goals = parse_query(text).expect(text);
    query(&program, &goals, Budget::default())
}

#[test]
fn left_recursion_hits_the_budget() {
    let program = parse_program("loop(X) :- loop(X).").unwrap();
    let goals = parse_query("loop(a)").unwrap();
    let answer = query(
        &program,
        &goals,
        Budget {
            steps: 50,
            depth: 8,
        },
    );
    assert_eq!(answer, Answer::No(Gap::Budget));
}

#[test]
fn occurs_check_blocks_a_cyclic_binding() {
    // Y = X and X = f(Y) would require Y = f(Y).
    let answer = ask("p(X, X).", "p(Y, f(Y))");
    assert!(matches!(answer, Answer::No(_)), "{answer:?}");
}

#[test]
fn a_free_variable_inside_a_structure_is_not_a_cycle() {
    let answer = ask("p(X).", "p(f(X))");
    assert!(matches!(answer, Answer::Yes { .. }), "{answer:?}");
}

#[test]
fn quoted_atom_keeps_commas_and_dollars() {
    let answer = ask(
        "lifted_from(nmea1, '$SDDPT,1.50,0.0*63').",
        "lifted_from(nmea1, Text)",
    );
    match answer {
        Answer::Yes { bindings } => {
            assert_eq!(
                bindings.get("Text"),
                Some(&Term::Atom("$SDDPT,1.50,0.0*63".into()))
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn comments_and_negative_integers_parse() {
    let answer = ask(
        "% heading\noffset(nmea1, -40).\n",
        "offset(nmea1, N), lt(N, 0)",
    );
    match answer {
        Answer::Yes { bindings } => assert_eq!(bindings.get("N"), Some(&Term::Int(-40))),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unknown_predicate_inside_a_rule_is_reported() {
    let answer = ask("go(X) :- missing(X).", "go(a)");
    match answer {
        Answer::No(Gap::UnknownPredicate { pred, arity }) => {
            assert_eq!(pred, "missing");
            assert_eq!(arity, 1);
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn first_success_is_not_enough_for_a_three_hop_chain() {
    let source = "
        edge(a, b).
        edge(a, c).
        edge(c, d).
        path(X, Z) :- edge(X, Y), edge(Y, Z).
    ";
    assert!(matches!(ask(source, "path(a, d)"), Answer::Yes { .. }));
    match ask(source, "path(a, z)") {
        Answer::No(Gap::NoMatch { .. }) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn unground_comparison_does_not_succeed() {
    let answer = ask("depth_mm(nmea1, 10).", "lt(D, 20)");
    assert!(matches!(answer, Answer::No(_)), "{answer:?}");
}

#[test]
fn two_parents_enumerate_both_children() {
    let program = parse_program(
        "
        parent(tom, liz).
        parent(tom, bob).
        ",
    )
    .unwrap();
    let goals = parse_query("parent(tom, Child)").unwrap();
    match query_all(&program, &goals, Budget::default(), 8) {
        AllAnswers::Complete { bindings } => {
            assert_eq!(bindings.len(), 2);
            assert_eq!(bindings[0].get("Child"), Some(&Term::Atom("liz".into())));
            assert_eq!(bindings[1].get("Child"), Some(&Term::Atom("bob".into())));
        }
        other => panic!("expected both children, got {other:?}"),
    }
    match query(&program, &goals, Budget::default()) {
        Answer::Yes { bindings } => {
            assert_eq!(bindings.get("Child"), Some(&Term::Atom("liz".into())));
        }
        other => panic!("query must keep the first child, got {other:?}"),
    }
}

#[test]
fn enumeration_limit_of_one_reports_cutoff() {
    let program = parse_program(
        "
        parent(tom, liz).
        parent(tom, bob).
        ",
    )
    .unwrap();
    let goals = parse_query("parent(tom, Child)").unwrap();
    match query_all(&program, &goals, Budget::default(), 1) {
        AllAnswers::LimitReached { bindings } => {
            assert_eq!(bindings.len(), 1);
            assert_eq!(bindings[0].get("Child"), Some(&Term::Atom("liz".into())));
        }
        other => panic!("expected enumeration cutoff, got {other:?}"),
    }
}

#[test]
fn bad_syntax_is_rejected() {
    let err = parse_program("parent(tom, bob)").unwrap_err();
    assert!(err.contains("line 1"), "{err}");
    assert!(parse_query("").is_err());
    let err = parse_program("parent(tom, 'unterminated).").unwrap_err();
    assert!(err.contains("line "), "{err}");
}

#[test]
fn reserved_builtin_head_is_rejected() {
    let err = parse_program("lt(1, 2).").unwrap_err();
    assert!(err.contains("lt/2"), "{err}");
    assert!(parse_program("lt(1, 2, 3).").is_ok());
    match ask("lt(1, 2, 3).", "lt(1, 2, 3)") {
        Answer::Yes { .. } => {}
        other => panic!("lt/3 remains a user predicate, got {other:?}"),
    }
}

#[test]
fn ground_add_and_sub_bind_the_result() {
    match ask(
        "depth_mm(nmea2, 1500).",
        "depth_mm(nmea2, A), add(A, 1500, D)",
    ) {
        Answer::Yes { bindings } => assert_eq!(bindings.get("D"), Some(&Term::Int(3000))),
        other => panic!("{other:?}"),
    }
    match ask("", "sub(8000, -1200, D)") {
        Answer::Yes { bindings } => assert_eq!(bindings.get("D"), Some(&Term::Int(9200))),
        other => panic!("{other:?}"),
    }
    match ask("", "add(1500, Off, D)") {
        Answer::No(Gap::NoMatch { goal }) => assert_eq!(goal, "add(1500, Off, D)"),
        other => panic!("{other:?}"),
    }
    match ask("", &format!("add({}, 1, D)", i64::MAX)) {
        Answer::No(Gap::NoMatch { .. }) => {}
        other => panic!("overflow must fail, got {other:?}"),
    }
}
