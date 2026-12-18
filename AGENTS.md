# AGENTS.md

Coconsole is a declarative Rust console framework. This file is the baseline for
agents working in the repository.

## Agent instructions

- Every repository has an `AGENTS.md` at its root. Read the nearest one above
  the file you are editing; the deeper file wins for the paths it covers.
- When unsure how to write something, you may consult the
  [supplemental writing guidance](https://github.com/ailuracollective/standards/tree/main/todo);
  it is optional advice, never contract. Essential rules live in this file and
  the repository's templates, not only on an external page.
- Open every pull request as a draft.
- Run the repository's checks before pushing, not only before opening a pull
  request.
- Keep scratch files, logs and generated briefs outside the repository.
- Record repository-specific rules, and every departure from the organization
  standards, in this file with a reason.

## Security and workflows

- Workflow permissions are minimal: each job declares only what it needs.
- A workflow that executes code from a pull-request head never receives secrets,
  and a policy check does not execute the code under review.
- Every workflow job sets `timeout-minutes`.
- Checkout sets `persist-credentials: false` unless credentials are required.

## Portable guidance and optional integrations

The rules outside this section are portable: they need no Ailura-specific tool,
command or service. The integrations below are optional to that guidance and
never prerequisites:

- **Supplemental writing guidance** (`ailuracollective/standards/todo`):
  advisory only; requires network access to GitHub; ignore it when unavailable.
- **Issue and PR skills** (`.agents/skills/`): require an agent supporting
  project-local skills and a GitHub repository; each `SKILL.md` states its
  optional integrations' prerequisites and behavior when absent.
- **Workflows** (`policy.yml` with `ailuracollective/actions`, `labels.yml`, and
  the opt-in `standard-sync.yml`): require GitHub Actions; the policy gate
  expects configured labels and `AILURA_PR_COMPLIANCE_TOKEN` for comments, label
  sync reads the standard labels by URL, and standard sync needs
  `AILURA_SYNC_TOKEN` and opens a draft pull request (`STANDARDS_REF` defaults
  to `latest-release`; `STANDARDS_OPT_IN` is only needed to list installed
  optional artifacts). When absent, rules remain conventions, labels are managed
  by hand, and updates are copied with the adoption CLI.

## Defaults

Link these; do not restate them:

- [.github/workflows/policy.yml](.github/workflows/policy.yml) — the
  contribution gate.
- [.github/workflows/ci.yml](.github/workflows/ci.yml),
  [.github/workflows/portability.yml](.github/workflows/portability.yml),
  [.github/workflows/qa.yml](.github/workflows/qa.yml) and
  [.github/workflows/release.yml](.github/workflows/release.yml) — Rust CI,
  portability, quality and release.
- [.github/ISSUE_TEMPLATE/](.github/ISSUE_TEMPLATE/) and
  [.github/PULL_REQUEST_TEMPLATE/](.github/PULL_REQUEST_TEMPLATE/) — the
  standard artifacts.

## Repository

- **Scope**: the workspace crates under `crates/`, the excluded
  `coconsole-internal-tools`, `docs/`, `plan/`, `references/` and `scripts/`.
  `target/` is scratch and never committed.
- **Stack**: Rust 2024 workspace plus Python scripts for repository checks; the
  public surface is declarative macros.
- **Layout and authority**: the
  [crate graph](docs/architecture/crate-boundaries.md) locates ownership before
  new dependencies; [specifications](docs/specifications/README.md) hold
  requirements, [ADRs](docs/decisions/README.md) decisions and the
  [plan](plan/README.md) delivery order. Normative text wins over the plan and
  issues ([Precedence](docs/specifications/README.md#precedence)).
- **Public API**: declarative only, with no parallel manual API or factories.
  Prefer normal ownership, lazy DI and separate sync/async paths.
- **Optional capabilities**: keep them optional. No mandatory Tokio, no TUI, no
  speculative abstractions or unused capability scaffolds. Reserved JSON feature
  wiring is not an implementation.
- **High-risk areas**: the public API and the hidden `__internal` generated-code
  ABI, normative documents, exit-status and output precedence, and the
  policy/release workflows.
- **Documentation**: Rustdoc beside the code; behavior in `docs/`;
  requirements in `docs/specifications/`; decisions in `docs/decisions/`.
- **Deviations from the standard**, with their reason:
  - `enable-status-comment = false` in `policy.yml`: policy results go to the
    check summary without a dedicated write credential.
  - `skip-actors: dependabot[bot]` in `policy.yml`: Dependabot rewrites
    pull-request bodies on rebase and cannot carry template metadata.
  - Action revisions are pinned to commits rather than major tags in the
    installed policy workflow.

## Skills

Project skills live in `.agents/skills/`: `issue-authoring` (org-contract
GitHub issues), `pr-delivery` (approval gate and PR checks), `branch-naming`
(branch and fork head refs) and `rust-best-practices` (idiomatic Rust; detail in
its `references/`). Read the matching `SKILL.md`; skills never replace the
specification, ADRs or repository checks.

## Commands

From the workspace root, after the documented toolchain setup
([Development](docs/development.md)):

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy -p coconsole --all-targets --features json --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo check --workspace --locked
cargo test --workspace --locked
cargo check -p coconsole --no-default-features --locked
python -m unittest discover -s scripts -p "test_*.py"
python scripts/check_architecture.py
python3 scripts/check_test_organization.py --current-substage 00.08
git diff --check
```

Markdown is linted with [rumdl](https://rumdl.dev); see
[docs/quality.md](docs/quality.md) and [docs/ci.md](docs/ci.md) for the halves
and exclusions. The Python command may be `python3`. `coconsole-cli` is a stub;
exercise declarative commands through the library and tests, and distinguish
skipped, unavailable or pending checks from a pass.

## Changing public behavior

Treat example syntax as illustrative until it compiles in an approved fixture.
The [open evidence register](docs/specifications/open-evidence.md) tracks
pending experiments; keep POCs out of production code. Report a missing
requirement instead of inventing a contract, and preserve current behavior
until a public-contract change passes the
[ADR process](docs/decisions/change-process.md). Keep Rustdoc, behavior and the
specification aligned; link evidence in the PR.

## Additional references

- [references/coding-standard.md](references/coding-standard.md) — canonical
  Rust coding standard (patterns, error policy, enforcement classification).
- Vendored skill provenance: `apollographql/skills@02e1fc5`, MIT license; see
  [rust-best-practices](.agents/skills/rust-best-practices/SKILL.md).
