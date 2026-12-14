# Rows with more cells than the header

Rendered Markdown drops the extra cells, so these are errors that --fix leaves alone.

A literal pipe in a cell:

|       | Type | Size   |
|-------|------|--------|
| value | 1|2  | varies |

A drawn layout whose header cells span columns:

| Header          | Payload   |
|-------|-------|-----|-----|
| count | sizes | buf | ... |
