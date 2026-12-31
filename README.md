# closed-kb

A small closed-world store of facts and conjunctive rules.

The query language accepts atoms, integers, variables, quoted atoms, conjunction, and the integer comparisons `lt`, `le`, `gt`, `ge`, and `eq`. Comparisons succeed only when both sides are ground integers.

Search backtracks through a conjunction. Fact order does not decide success when a later clause can still satisfy the query.

A failed query names a gap:

- `unknown predicate` when no clause head and no comparison builtin uses that name and arity
- `no match` for the inner goal that blocked the query, with variables replaced by the values already bound
- `budget` when the step or depth limit stops the search

A successful query returns the first binding set. This crate does not lift documents, open endpoints, or emit hardware.
