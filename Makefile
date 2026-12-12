# Coconsole — local development shortcuts.
#
# Targets mirror the commands documented in AGENTS.md ("Development and
# verification") and docs/quality.md. Those documents are the source of
# truth: when a documented command changes, update it here in the same
# change. CI (.github/workflows/ci.yml) runs the same commands
# directly and does not use this file.
#
# Bare = global, `-md` = Markdown, `-rs` = Rust.

# Python executable name differs by platform (`python` vs `python3`);
# override when needed, e.g. `make verify PYTHON=python`.
PYTHON ?= python3

# Native rumdl preferred; uvx otherwise.
ifeq ($(shell command -v rumdl),)
RUMDL ?= uvx rumdl
else
RUMDL ?= rumdl
endif

help:
	@echo "Coconsole — available targets:"
	@echo "  make verify              Full gate: check + tests + fixtures"
	@echo "  make check               Global checks (format, lint, cargo)"
	@echo "  make check-md            Markdown checks (gated rumdl)"
	@echo "  make check-rs            Rust checks (default + minimal cargo)"
	@echo "  make fmt                 Format Rust and Markdown (apply)"
	@echo "  make fmt-check           Check Rust and Markdown formatting"
	@echo "  make lint                Lint Rust and Markdown"
	@echo "  (suffixes: -md Markdown-only, -rs Rust-only)"
	@echo "  make test                Test the workspace (default features)"
	@echo "  make test-minimal        Test the minimal facade (--no-default-features)"
	@echo "  make test-scripts        Run the Python script tests"
	@echo "  make test-signals        Test the signal bridge (signals and signals,tokio)"
	@echo "  make check-test-organization Test-organization guard (stage 00.08)"
	@echo "  make fixtures            Run the downstream macro diagnostic fixtures"
	@echo "  make test-tools          Test the internal-tools hooks crate"
	@echo "  make code-analysis       Code-metrics gate (needs rust-code-analysis-cli)"
	@echo "  make diff-check          Check for whitespace errors in the diff"
	@echo "  make clean               Remove build artifacts (cargo clean)"
	@echo ""
	@echo "Override the Python executable with PYTHON=..., e.g. make verify PYTHON=python"

.PHONY: help verify check check-md check-md-full check-rs check-rs-default check-rs-minimal fmt fmt-rs fmt-md fmt-check fmt-check-rs fmt-check-md lint lint-rs lint-md clippy clippy-signals test test-minimal test-signals test-scripts check-architecture check-test-organization fixtures test-tools code-analysis semgrep sonar-dry-run diff-check clean

# Full gate; exclusions explained in docs/quality.md.
verify: check test test-minimal test-signals test-scripts fixtures test-tools diff-check

fmt-rs:
	cargo fmt --all

fmt-check-rs:
	cargo fmt --all -- --check

clippy:
	cargo clippy --workspace --all-targets --locked -- -D warnings

check-rs-default:
	cargo check --workspace --locked

test:
	cargo test --workspace --locked

check-rs-minimal:
	cargo check -p coconsole --no-default-features --locked

test-minimal:
	cargo test -p coconsole --no-default-features --locked

test-scripts:
	$(PYTHON) -m unittest discover -s scripts -p "test_*.py"

check-architecture:
	$(PYTHON) scripts/check_architecture.py

check-test-organization:
	$(PYTHON) scripts/check_test_organization.py --current-substage 00.08

clippy-signals:
	cargo clippy -p coconsole --all-targets --features signals --locked -- -D warnings

test-signals:
	cargo test -p coconsole --no-default-features --features signals --test signal_cancellation --locked
	cargo test -p coconsole --no-default-features --features signals,tokio --test signal_cancellation --locked

fixtures:
	cargo fetch --locked
	$(PYTHON) crates/coconsole-macros/tests/run-fixtures.py

test-tools:
	cargo test --locked --manifest-path tools/internal-tools/Cargo.toml

# Flags and thresholds come from rust-code-analysis.toml.
code-analysis:
	$(PYTHON) scripts/run_code_analysis.py

# Local rules in .semgrep.yml plus the p/rust registry ruleset; the severity
# filter and --error gate are the same command the CI semgrep job runs.
semgrep:
	semgrep scan --config .semgrep.yml --config p/rust --severity WARNING --severity ERROR --error --metrics=off crates

# Local-only SonarQube check (no CI job, no server for now): resolves
# the [workspace.metadata.sonar] table plus SONAR_HOST_URL/SONAR_TOKEN
# from the environment and prints the would-be invocation without
# contacting any server (scanner install:
# cargo install cargo-sonar-scanner --version 1.1.0 --locked).
sonar-dry-run:
	cargo sonar-scanner --dry-run

check-md-full:
	$(RUMDL) check .

fmt-md:
	$(RUMDL) fmt .

fmt-check-md:
	$(RUMDL) fmt --check .

# MD013 enforced at 80 columns; .rumdl.toml enables reflow for
# prose and exempts code blocks, whose lines cannot wrap.
lint-md:
	$(RUMDL) check .

fmt: fmt-rs fmt-md

fmt-check: fmt-check-rs fmt-check-md

lint-rs: clippy clippy-signals check-architecture check-test-organization

lint: lint-rs lint-md

check-rs: check-rs-default check-rs-minimal

check-md: lint-md

check: fmt-check-rs lint check-rs

diff-check:
	git diff --check

clean:
	cargo clean
