# AGENTS.md

Coconsole is a declarative Rust console framework; this file is the baseline
for agents working in the repository, and each workspace crate refines it.

## Agent instructions

- Every repository has an `AGENTS.md` at its root. Read the nearest one above
  the file you are editing; the deeper file wins for the paths it covers.
- When unsure how to write something, start with the
  [supplemental writing guidance index](https://github.com/ailuracollective/standards/blob/main/todo/README.md);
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

- **Supplemental writing guidance** (`ailuracollective/standards/todo`, indexed
  by its `README.md`): advisory only; requires network access to GitHub; ignore
  it when unavailable.
- **Issue and PR skills** (`.agents/skills/`): require an agent supporting
  project-local skills and a GitHub repository; each `SKILL.md` states its
  optional integrations' prerequisites and behavior when absent.
- **Workflows** (`policy.yml`, `triage.yml` and `labels.yml`, plus the opt-in
  `ci.yml`, `prepare.yml`, `release.yml` and `standard-sync.yml`): require
  GitHub Actions; the policy gate expects configured labels and
  `AILURA_PR_COMPLIANCE_TOKEN` for comments, label sync reads the standard
  labels by URL, and standard sync needs `AILURA_SYNC_TOKEN` and opens a draft
  pull request (its `STANDARDS_REF` and `STANDARDS_OPT_IN` repository variables
  default to `latest-release` and the core set). When absent, rules remain
  conventions, labels are managed by hand, and updates are copied with the
  adoption CLI.

## Defaults

Link these; do not restate them:

- [.github/workflows/policy.yml](.github/workflows/policy.yml) and
  [.github/workflows/triage.yml](.github/workflows/triage.yml) — the
  contribution gate and issue triage.
- [.github/workflows/labels.yml](.github/workflows/labels.yml) — label sync.
- [.github/workflows/ci.yml](.github/workflows/ci.yml),
  [.github/workflows/portability.yml](.github/workflows/portability.yml),
  [.github/workflows/qa.yml](.github/workflows/qa.yml) and
  [.github/workflows/release.yml](.github/workflows/release.yml) — Rust CI,
  portability, quality and release.
- [.github/ISSUE_TEMPLATE/](.github/ISSUE_TEMPLATE/) and
  [.github/PULL_REQUEST_TEMPLATE/](.github/PULL_REQUEST_TEMPLATE/) — the
  standard artifacts.

## Repository conventions

- **Scope**: the workspace crates under `crates/`, the excluded
  `tools`, `docs/` and `scripts/`. `target/` is scratch and
  never committed.
- **Stack**: Rust 2024 workspace plus Python scripts for repository checks; the
  public surface is declarative macros.
- **Layout and authority**: the
  crate graph locates ownership before
  new dependencies. Normative text wins.
- **Per-crate documentation**: every workspace crate has its own `README.md`
  (entry point) and `AGENTS.md` (crate rules); the crate file wins for its
  paths and should refine, not repeat, this one.
- **Public API**: declarative only, with no parallel manual API or factories.
  Prefer normal ownership, lazy DI and separate sync/async paths.
- **Optional capabilities**: keep them optional. No mandatory Tokio, no TUI, no
  speculative abstractions or unused capability scaffolds. Reserved JSON
  feature wiring is not an implementation.
- **High-risk areas**: the public API and the hidden `__internal` generated-code
  ABI, normative documents, exit-status and output precedence, and the
  policy/release workflows.
- **Documentation**: Rustdoc beside the code; behavior in `docs/`.
- **Definition of done**: the Commands below and the CI gates.
- **Deviations from the standard**, with their reason:
  - `enable-status-comment: false` in `policy.yml`: policy results go to the
    check summary without configuring `AILURA_PR_COMPLIANCE_TOKEN` or a comment
    credential.

## Skills

Project skills live in `.agents/skills/`: the adopted standard skills
(`issue-writing`, `pr-writing`, `standards-guidance`, `skill-writing`,
`standard-sync`, `documentation-review`, `documentation-writing`,
`documentation-architecture`, `adr-writing`, `label-management`,
`workflow-writing`) plus the repository's own `issue-authoring` (org-contract
GitHub issues), `pr-delivery` (approval gate and PR checks), `branch-naming`
(branch and fork head refs) and `rust-best-practices` (idiomatic Rust; detail in
its own reference files). Read the matching `SKILL.md`; skills never replace
the repository checks.

## Commands

From the workspace root, after the documented toolchain setup
(Development):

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
git diff --check
```

Markdown is linted with [rumdl](https://rumdl.dev); see
docs/quality.md and docs/ci.md for the halves
and exclusions. The Python command may be `python3`. `coconsole-cli` is the
developer CLI; exercise declarative commands through the library and tests, and
distinguish skipped, unavailable or pending checks from a pass.

## Changing public behavior

Treat example syntax as illustrative until it compiles in an approved fixture.
Keep experimental code out of production code. Report a missing requirement
instead of inventing a contract, and preserve current behavior until a
public-contract change is approved. Keep Rustdoc and behavior aligned; link
evidence in the pull request.

## Additional references

- Vendored skill provenance: `apollographql/skills`, MIT license; see
  [rust-best-practices](.agents/skills/rust-best-practices/SKILL.md).
