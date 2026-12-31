# closed-kb guide

## Closed world

The store contains only the clauses you loaded. `parent(tom, ann)` fails when the only parent fact is `parent(tom, bob)`. The failure is useful only because the gap names `parent(tom, ann)`. An unknown name, `mother/2`, means the program never defined that predicate. Those two repairs are different: one adds a fact, the other adds a predicate.

## How a gap is chosen

The solver first tries the whole query with backtracking. If that fails, it finds the first query goal that cannot succeed after the goals before it have succeeded. If that goal is a rule, it walks into the rule body and reports the inner goal. Variables are replaced by the values already bound, so a failed depth check can read `ge(1500, 2000)` rather than `ge(D, 2000)`.

## Why backtracking matters

A conjunction is not a pipeline that keeps the first match. `parent(X, Y), parent(Y, Z)` may need a later `Y`. The battle tests place the dead-end parent first and still expect `grandparent(tom, ann)` to succeed.

## Budgets

Each goal resolution counts a step. Entering a rule counts depth. When either limit is hit, the answer is `Budget`. That answer means "not decided", not "false".

## Loading lifted facts

`nmea-lift` writes clauses such as:

```prolog
depth_mm('nmea2', 1500).
fix_quality('nmea1', 1).
```

Append rules after those clauses. Query `safe_pair('nmea1', 'nmea2')` only after both sentences were accepted. A rejected checksum line never became a fact, so the query gap is the right place to notice the absence.

## What this is not

This is not ISO Prolog, not a retrieval system, and not a hardware compiler. `prolog-hdl` is a separate crate with a different success rule: its query must derive hardware goals.
