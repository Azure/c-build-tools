# Aligned tables

| Name   | Value | Notes          |
|--------|------:|:--------------:|
| first  | 1     | plain          |
| second | 22    | `a \| b` pipes |

| Check | Result |
| ----- | ------ |
| emoji | 🤖 ok  |

- A table in a list item:

  | Key | Meaning |
  |-----|---------|
  | k   | v       |

Tables in code blocks are not checked:

```text
| a | b |
|---|---|
| misaligned row | x |
```

A line that starts with a pipe but has no delimiter row is not a table:

| just text |

A row with more cells than the header is skipped: a literal pipe in a cell, or cells that span columns:

|       | Type | Size   |
|-------|------|--------|
| value | 1|2  | varies |

| Header          | Payload   |
|-------|-------|-----|-----|
| count | sizes | buf | ... |
