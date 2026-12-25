# Hugin

Personal dashboard for one person on one Android phone: Garmin health data, calorie tracking, habits. Local-first, no server.

## Read first

- `docs/concept.md`: what Hugin does.
- `docs/architecture.md`: layout and how the parts talk.
- `docs/decisions.md`: settled decisions. Do not reopen them; a new one goes through `/adr`.
- `docs/specs/`: one file per feature. Only a spec with `status: ready` is implemented (`/implement`).
- `docs/design/`: screens and tokens from the design canvas.
- `crates/CLAUDE.md` and `android/CLAUDE.md`: the rules of each side.

## Rules

- Tooling comes from the flake dev shell (direnv, or `nix develop -c <command>`). A missing tool goes into `nix/devshell.nix`, never installed globally.
- `just check` is the gate before every commit and in CI. It takes minutes: run it in the background. Never run it in the middle of a rebase: it adds files to the index. While working, run `cargo` and `gradle` directly for the part you touch.
- Commits are Conventional Commits with a scope and a body: `type(scope): summary`, a blank line, then a short body saying what changed and why. No one-liners, whatever a global rule says.
- Commit messages and PR descriptions never mention a Claude session: no session link, no `Claude-Session:` trailer, no `Co-Authored-By`.
- One change per branch, landed by a squashed PR. Never commit to `master`. Push to `master` only when the user asks for exactly that; one request covers one push, and subagents never do it. The PR title is the Conventional Commit that lands, its description the body; release-please turns them into versions and `CHANGELOG.md`.
- Tests only for pure logic in the Rust crates whose wrong result would not be obvious on screen: numbers, schedules, parsing, migrations, export. Fast, through public functions, no mocks. No Android, UI or bridge tests, no coverage goals.
- When behaviour changes, update `docs/concept.md` or the spec in the same change.
- Every doc, rule and agent definition stays as short as possible: rules only, no history, no rationale essays. Replace outdated text, do not append.
- No dead code, no speculative abstractions, no dependency without need.
- Never log or commit personal data or secrets (health data, API keys, the release key).
- No em dashes or en dashes anywhere.
