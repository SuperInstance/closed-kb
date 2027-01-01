# closed-kb agent contract

## Call

1. `parse_program(source)` returns `Program` or a syntax error string. The string starts with `line N:` when the parser can know the line. A clause head that is a reserved builtin is a parse error that names that predicate.
2. `parse_query(text)` returns goals or a syntax error string. The string starts with `line N:` when the parser can know the line.
3. `query(&program, &goals, budget)` returns the first `Answer`.
4. `query_all(&program, &goals, budget, limit)` returns `AllAnswers` when every distinct binding set is required.

## Success

`Answer::Yes { bindings }` maps each query variable to a resolved `Term`. A ground query returns an empty map.

`AllAnswers::Complete { bindings }` lists every distinct binding set, in search order. `AllAnswers::LimitReached { bindings }` holds the collected answers and means at least one further distinct answer exists. Do not treat `LimitReached` as complete.

## Failure

| Result | Agent action |
|---|---|
| parse `Err` | fix the text; do not query. The message names a line when known, and names a reserved predicate when a clause head uses one |
| `UnknownPredicate` | the name or arity is absent from the program |
| `NoMatch { goal }` | report the named goal; it is the blocked inner goal |
| `Budget` | raise the budget or bound the program; do not report the query as false |
| `AllAnswers::LimitReached` | raise `limit` or report the cutoff; do not claim the list is finished |
| `AllAnswers::No(Budget)` | the enumeration did not finish; do not treat it as an empty list |

## Invariants

- Clause order is preserved. Search still backtracks.
- Comparisons require ground integers.
- `add/3` and `sub/3` require ground integer addends. The third argument is unbound or equal to the checked `i64` result. Overflow fails. An unbound addend fails and the gap names that goal.
- Reserved builtin heads are `lt/2`, `le/2`, `gt/2`, `ge/2`, `eq/2`, `add/3`, and `sub/3`. `parse_program` rejects them. The same name with another arity is a user predicate.
- `query` returns the first answer. Do not assume it is the only answer.
- `query_all` returns distinct binding sets. A repeated proof is one answer.
- A budget stop during `query_all` is `No(Budget)`, even if some answers were already found.

## Out of scope

Document retrieval, NMEA parsing, hardware emission, and open-world reasoning.

## Does not prove

`Yes` is closed-world derivation. It does not prove document retrieval, sensor truth, or an open-world unknown.
