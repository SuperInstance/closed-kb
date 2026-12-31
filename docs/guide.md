# closed-kb guide

## Closed world

The store contains only the clauses you loaded. `parent(tom, ann)` fails when the only parent fact is `parent(tom, bob)`. The failure is useful only because the gap names `parent(tom, ann)`. An unknown name, `mother/2`, means the program never defined that predicate. Those two repairs are different: one adds a fact, the other adds a predicate.

## Builtins

Comparisons `lt/2`, `le/2`, `gt/2`, `ge/2`, and `eq/2` succeed only when both sides are ground integers. Arithmetic `add/3` and `sub/3` succeed only when the first two arguments are ground integers and the third is unbound or equal to the checked `i64` result. An unbound third argument is bound to that result. Overflow fails the goal. An unbound addend fails, and the gap names that `add` or `sub` goal. These builtins do not search for a missing number.

A program clause whose head is one of those reserved name-and-arity pairs is rejected at parse time. The error names the reserved predicate, for example `lt/2`. A different arity is not reserved: `lt(1, 2, 3).` is a user fact. Before this rule, a fact `lt(1, 2).` parsed and was ignored, because the builtin ran before clause search.

## Parse errors

`parse_program` and `parse_query` return a string. When the parser can know the line, the string starts with `line N:`. A missing `.` on the first line reports line 1. The same error on the second clause reports line 2. Comments and blank lines count.

## How a gap is chosen

The solver first tries the whole query with backtracking. If that fails, it finds the first query goal that cannot succeed after the goals before it have succeeded. If that goal is a rule, it walks into the rule body and reports the inner goal. Variables are replaced by the values already bound, so a failed depth check can read `ge(1500, 2000)` rather than `ge(D, 2000)`.

## Why backtracking matters

A conjunction is not a pipeline that keeps the first match. `parent(X, Y), parent(Y, Z)` may need a later `Y`. The battle tests place the dead-end parent first and still expect `grandparent(tom, ann)` to succeed.

## First answer and every answer

`query` stops at the first success. For `parent(tom, Child)` with facts `liz` then `bob`, that first set binds `Child` to `liz`. The second child is still in the program. Backtracking used it only when a later goal needed another `Y`.

`query_all(program, goals, budget, limit)` continues the same search and records each distinct binding set for the query variables, in search order. A later proof that repeats a binding set is dropped. A ground query that succeeds once returns one empty map.

`limit` caps how many answers are kept. If the search then finds one more distinct answer, the result is `LimitReached` with the answers collected so far. That flag is the report that enumeration was cut off. A limit equal to the number of answers is `Complete`, because the search finished.

If the budget stops the search, `query_all` returns `No(Budget)`. That includes the case where one answer was already found and a later branch did not finish. Budget means not decided. It is not an empty list and not a complete list.

Call `query` when one witness is enough. Call `query_all` when the caller needs the set: both children, every matching sensor, or a check that a second answer exists.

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
