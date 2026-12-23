---
name: spec
description: Turn a feature idea into a spec file in docs/specs/.
argument-hint: <feature idea>
disable-model-invocation: true
---

Write a spec for: $ARGUMENTS

1. Read `docs/concept.md`, `docs/decisions.md`, `docs/design/` and the existing specs.
2. Ask the user the open product questions, one at a time. Never ask what those documents already answer.
3. Write `docs/specs/NNN-<name>.md` from `docs/specs/TEMPLATE.md` with the next free number. One screenful at most; split a feature that needs more.
4. Set `status: ready` once the user confirms the spec, else leave `draft`.
