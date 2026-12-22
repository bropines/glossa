# {{name}}

A Glossa {{runtime}} module (`{{id}}`).

## Check and test

Run these from this folder:

```bash
glossa-cli module check .
glossa-cli module test .
```

To run cases against the live service instead of the offline fixtures in
`tests/`:

```bash
glossa-cli module test --live .
```

## Layout

- `module.toml` — manifest: id, capabilities, runtime, network permissions, and options.
- `{{entry}}` — module entry point.
- `tests/basic.toml` — offline test cases with mocked HTTP replies.
