# closed-kb agent contract

## Call

1. `parse_program(source)` returns `Program` or a syntax error string.
2. `parse_query(text)` returns goals or a syntax error string.
3. `query(&program, &goals, budget)` returns `Answer`.

## Success

`Answer::Yes { bindings }` maps each query variable to a resolved `Term`. A ground query returns an empty map.

## Failure

| Result | Agent action |
|---|---|
| parse `Err` | fix the text; do not query |
| `UnknownPredicate` | the name or arity is absent from the program |
| `NoMatch { goal }` | report the named goal; it is the blocked inner goal |
| `Budget` | raise the budget or bound the program; do not report the query as false |

## Invariants

- Clause order is preserved. Search still backtracks.
- Comparisons require ground integers.
- The first answer wins. Do not assume it is the only answer.

## Out of scope

Document retrieval, NMEA parsing, hardware emission, and open-world reasoning.
