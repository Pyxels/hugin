---
name: implement
description: Implement a ready spec from docs/specs/ on a branch and open a PR.
argument-hint: <spec file>
disable-model-invocation: true
---

Implement the spec `$ARGUMENTS`.

1. Start the `implementer` agent with the spec.
2. Start the `reviewer` agent on the branch, with the screenshot paths. Send its findings to the same implementer until it reports `CLEAN`.
3. Look at the screenshots yourself and show them to the user with the judgment calls and what was not checked.
4. Set the spec to `status: done` with its acceptance boxes ticked, push, and open a PR. Its title is the Conventional Commit that lands; its description says what changed and why, names the spec and lists what to try on the phone.
5. Suggest fixes for the friction the agents reported.

Pass a question on to the user only when the spec leaves a product question open or a decision would have to change.
