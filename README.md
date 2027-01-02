# closed-kb

[Source](https://github.com/SuperInstance/closed-kb) · [API docs](https://docs.rs/closed-kb) · [crates.io](https://crates.io/crates/closed-kb)

`closed-kb` answers questions over facts and rules that are already written. The world is closed: a predicate that exists, with no matching clause, is a failed match. A predicate that was never defined is a different failure. Search backtracks, so the order of facts does not hide a later answer.

This crate does not read documents, lift NMEA, or open a network endpoint.

## Install

```sh
cargo add closed-kb
```

Library name: `closed_kb`.

## Level 1 — ask a fact

```rust
use closed_kb::{parse_program, parse_query, query, Answer, Budget};

let program = parse_program("parent(tom, bob).").unwrap();
let goals = parse_query("parent(tom, bob)").unwrap();
match query(&program, &goals, Budget::default()) {
    Answer::Yes { bindings } => println!("yes {bindings:?}"),
    Answer::No(gap) => println!("no {gap:?}"),
}
```

A missing fact names the goal:

```text
parent(tom, bob).
?- parent(tom, ann)
=> no match parent(tom, ann)
```

An unknown predicate is separate:

```text
?- mother(tom, ann)
=> unknown predicate mother/2
```

## Level 2 — rules, variables, and comparisons

```prolog
depth_mm(nmea2, 1500).
shallow_depth(S) :- depth_mm(S, D), lt(D, 2000).
```

```rust
let goals = parse_query("shallow_depth(nmea2)").unwrap();
```

Variables start with an uppercase letter or `_`. Atoms start with a lowercase letter, or they are single-quoted. Quoted atoms may contain commas, which is how a lifted NMEA sentence is stored.

Comparisons are `lt`, `le`, `gt`, `ge`, and `eq`. Both sides must be ground integers. `lt(D, 2000)` fails while `D` is unbound. It does not search for a number.

Arithmetic is `add/3` and `sub/3`. The first two arguments must be ground integers. The third argument succeeds when it is unbound, and is then bound to the checked `i64` result, or when it already equals that result. Overflow is a failed goal, not a wrap. These builtins do not search for a missing addend: `add(1500, Off, D)` fails while `Off` is unbound, and the gap names that goal. There is no `is/2`, no lists, and no floating point.

A clause head may not be a reserved builtin: `lt/2`, `le/2`, `gt/2`, `ge/2`, `eq/2`, `add/3`, or `sub/3`. `parse_program` rejects that clause and names the reserved predicate. The same name with a different arity, such as `lt/3`, remains a user predicate. Query goals still call the builtins.

Parse errors include a line number when the parser can know it, as `line N:` followed by the rest of the message.

## Level 3 — backtracking

```prolog
parent(tom, liz).
parent(tom, bob).
parent(bob, ann).
grandparent(X, Z) :- parent(X, Y), parent(Y, Z).
```

`grandparent(tom, ann)` succeeds even though the first `parent(tom, Y)` binds `Y` to `liz`. The solver returns to `parent` and tries `bob`. A first-success engine can miss that answer when the dead-end fact is listed first.

The battle test checks both fact orders, and a three-hop path that needs the second edge.

## Level 4 — gaps, budgets, and the occurs check

A failed query returns one gap:

| Gap | When |
|---|---|
| `UnknownPredicate { pred, arity }` | no clause head and no builtin has that name and arity, including predicates reached through rule bodies |
| `NoMatch { goal }` | the inner goal that blocked the query, with variables replaced by values already bound |
| `Budget` | the step or depth limit stopped the search |

Example: depth `1500` and the rule `ge(D, 2000)` fails as `no match ge(1500, 2000)`.

Default budget: 10,000 steps and depth 64. Left recursion such as `loop(X) :- loop(X).` returns `Budget` instead of running forever.

Unification has an occurs check. `p(X, X)` does not unify with `p(Y, f(Y))`, because that would require `Y = f(Y)`.

`query` returns the first binding set only. Call `query_all` when every distinct answer matters.

```rust
use closed_kb::{parse_program, parse_query, query_all, AllAnswers, Budget};

let program = parse_program("parent(tom, liz).\nparent(tom, bob).").unwrap();
let goals = parse_query("parent(tom, Child)").unwrap();
match query_all(&program, &goals, Budget::default(), 8) {
    AllAnswers::Complete { bindings } => println!("{} answers", bindings.len()),
    AllAnswers::LimitReached { bindings } => {
        println!("stopped after {} answers; more exist", bindings.len())
    }
    AllAnswers::No(gap) => println!("no {gap:?}"),
}
```

`limit` is the maximum number of answers to keep. If another distinct binding set exists after that, the result is `LimitReached`. The collected answers are still returned, so the cutoff is visible.

`query_all` keeps search order and drops a later proof that repeats the same binding set. A finished search with no answers returns the same gap as `query`. If the budget stops the search, the result is `No(Budget)`, even when some answers were already found. Budget means the list is not decided.

Use `query` for a yes-or-no check or the first witness. Use `query_all` to list children, paths, or any other set of bindings.

## What a yes answer does not prove

`Yes` means the written clauses derive the query under the closed-world rule. It does not mean a document was retrieved, a sensor was right, or a missing fact was merely unknown to the author. If the fact was never written, the closed world treats it as absent.

`Yes` does not mean the fact is current. Facts have no age, and one old fact is enough. Given readings over time, `ok(S) :- depth_mm(S, D), ge(D, 2000).` and the query `ok(S)` still answer yes from an old deep reading after a newer shallow one, and after the instrument stops. If the answer drives an action, give `parse_program` only the newest reading from each instrument, and leave it out once it is too old. [`newest-only`](https://crates.io/crates/newest-only) keeps just the newest reading and drops it when it is too old.

## For agents

1. Parse with `parse_program` and `parse_query`. A syntax error is not a `No` answer. The error names a line when the parser can know it. A reserved builtin head is a parse error.
2. Call `query` for the first binding set. Call `query_all` when every distinct answer is required. Pass a `limit`, and treat `LimitReached` as a cutoff, not as a complete list.
3. On `Answer::No` or `AllAnswers::No`, branch on the gap. `UnknownPredicate` means the program is incomplete. `NoMatch` means the goal is known and underivable. `Budget` means the search was cut off.
4. Do not treat `Budget` as a missing fact, and do not treat a budget stop during enumeration as a finished empty list.
5. Load facts from `nmea-lift` only through `facts_as_lines`, so atoms stay quoted.
6. Read [docs/guide.md](docs/guide.md) and [docs/agents.md](docs/agents.md).

## Language limits

No cut, no lists, no disjunction, no negation, no `assert`, no `is/2`, no floating point. Conjunction is the comma. Each clause ends with `.`. Comments start with `%`.

## Related crates

- [`nmea-lift`](https://crates.io/crates/nmea-lift): writes boat-instrument facts this crate can query
- [`vcd-facts`](https://crates.io/crates/vcd-facts): writes simulation facts this crate can query
- [`clock-step`](https://crates.io/crates/clock-step): takes a yes from here as its `permit`
- [`frozen-guard`](https://crates.io/crates/frozen-guard): checks a yes-or-no rule on every input instead

## License

MIT OR Apache-2.0.
