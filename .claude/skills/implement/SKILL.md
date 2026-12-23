---
name: implement
description: Implement a ready spec from docs/specs/ on a branch and open a PR.
argument-hint: <spec file>
disable-model-invocation: true
---

Implement the spec `$ARGUMENTS`.

1. Read the spec, `docs/architecture.md`, `docs/decisions.md` and the designs the spec names. Stop if its status is not `ready` or it contradicts a decision.
2. Branch from `master` as `feat/<spec-name>` and set the spec to `status: in-progress`.
3. Implement from the inside out: module crate, bridge, screen.
4. Run `just check` until it passes.
5. Run the `reviewer` agent on the branch and fix its findings, until it reports `CLEAN`.
6. Set the spec to `status: done` with its acceptance boxes ticked, push, and open a PR. Its title is the Conventional Commit that lands; its description says what changed and why, names the spec and lists what to try on the phone.

Decide small things yourself. Ask only when the spec leaves a product question open or a decision would have to change.
