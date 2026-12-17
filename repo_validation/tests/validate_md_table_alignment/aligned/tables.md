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

