# closed-kb agent contract

## Call

1. `parse_program(source)` returns `Program` or a syntax error string.
2. `parse_query(text)` returns goals or a syntax error string.
3. `query(&program, &goals, budget)` returns the first `Answer`.
4. `query_all(&program, &goals, budget, limit)` returns `AllAnswers` when every distinct binding set is required.

## Success

`Answer::Yes { bindings }` maps each query variable to a resolved `Term`. A ground query returns an empty map.

`AllAnswers::Complete { bindings }` lists every distinct binding set, in search order. `AllAnswers::LimitReached { bindings }` holds the collected answers and means at least one further distinct answer exists. Do not treat `LimitReached` as complete.

## Failure

| Result | Agent action |
|---|---|
| parse `Err` | fix the text; do not query |
| `UnknownPredicate` | the name or arity is absent from the program |
| `NoMatch { goal }` | report the named goal; it is the blocked inner goal |
| `Budget` | raise the budget or bound the program; do not report the query as false |
| `AllAnswers::LimitReached` | raise `limit` or report the cutoff; do not claim the list is finished |
| `AllAnswers::No(Budget)` | the enumeration did not finish; do not treat it as an empty list |

## Invariants

- Clause order is preserved. Search still backtracks.
- Comparisons require ground integers.
- `query` returns the first answer. Do not assume it is the only answer.
- `query_all` returns distinct binding sets. A repeated proof is one answer.
- A budget stop during `query_all` is `No(Budget)`, even if some answers were already found.

## Out of scope

Document retrieval, NMEA parsing, hardware emission, and open-world reasoning.
