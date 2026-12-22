# Working on {{name}}

This directory is a Glossa {{runtime}} module (`{{id}}`).

## Key files

- `module.toml` — manifest (capabilities, runtime, entry point, `[permissions] network`, `[[options]]`).
- `{{entry}}` — entry point implementing the declared capability.
- `tests/basic.toml` — offline fixtures using `[[case.http]]` mocks.

## Rules

- Every external host used by `host.fetch` / `host.http` must be listed in
  `[permissions] network` in `module.toml`.
- Never commit API keys, tokens, or passwords; test fixtures use obvious fakes.
- Report user-facing errors with `ModuleError(kind, message)` (e.g.
  `missing_credential`, `rate_limited`, `not_found`, `http`, `bad_response`).
- Keep changes minimal and keep `glossa-cli module check .` and
  `glossa-cli module test .` passing.

## Commands

```bash
glossa-cli module check .
glossa-cli module test .
```
