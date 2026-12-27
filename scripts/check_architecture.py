"""Verify Coconsole's declared crate boundaries and resolved feature paths."""
import json
import re
import subprocess
import sys

from support import ROOT, cfg_test_start

# Consumer -> (normal, dev). Keep synchronized with docs/architecture/crate-boundaries.md.
CORE = "coconsole-core"
FACADE = "coconsole"
CONTAINER = "coconsole-container"
RUNTIME = "coconsole-runtime"
CONFIG = "coconsole-config"
VALIDATION = "coconsole-validation"
MACROS = "coconsole-macros"
PROMPTER = "coconsole-prompter"
TESTING = "coconsole-testing"
CLI = "coconsole-cli"
ALLOWED = {
    CORE: (set(), set()),
    CONTAINER: ({CORE, RUNTIME}, {CORE}),
    RUNTIME: (set(), set()),
    CONFIG: ({CORE, VALIDATION}, {CORE, VALIDATION}),
    VALIDATION: (set(), set()),
    PROMPTER: (set(), set()),
    # Macros own their host-side validation grammar; dev-only
    # facade/config/validation edges serve the trybuild UI tests.
    MACROS: (set(), {FACADE, CONFIG, VALIDATION}),
    FACADE: ({CORE, CONTAINER, CONFIG, MACROS, VALIDATION, PROMPTER}, {CORE, CONTAINER, CONFIG, MACROS}),
    TESTING: ({FACADE, CORE}, {FACADE, CORE}),
    CLI: ({FACADE}, {FACADE, TESTING}),
}
CLAP = {"clap", "clap_builder", "clap_derive"}
TOKIO = {"tokio", "tokio-macros"}
SIGNALS = {"ctrlc"}
JSON_SERDE = {"serde", "serde_core", "serde_json", "itoa", "ryu", "memchr"}
CORE_FORBIDDEN = CLAP | TOKIO | SIGNALS | JSON_SERDE
CONSUMER_FORBIDDEN = {TESTING, CLI, "ratatui"}


def declarations(packages):
    errors = []
    names = {p["name"] for p in packages}
    if names != ALLOWED.keys():
        errors.append(f"Workspace package mismatch: {sorted(names ^ ALLOWED.keys())}")
    for package in packages:
        name = package["name"]
        if name not in ALLOWED:
            continue
        normal, dev = ALLOWED[name]
        for dep in package["dependencies"]:
            target = dep["name"]  # Underlying package, even if renamed.
            kind = dep["kind"] or "normal"
            allowed = {"normal": normal, "dev": dev}.get(kind, set())
            # Non-optional edges are judged by cargo-strata (strata.toml,
            # verified on 0.5.2); the checker retains optional edges,
            # which strata's resolved graph does not judge.
            if dep["optional"] and target in ALLOWED and target not in allowed:
                errors.append(f"Forbidden {kind} edge: {name} -> {target}")
            if name == CORE and target in CORE_FORBIDDEN:
                errors.append(f"Forbidden core dependency: {target}")
            if name == FACADE and target == CONFIG and kind == "normal" and not dep["optional"]:
                errors.append("Facade configuration dependency must be optional")
        if name == FACADE:
            macros = [
                dep for dep in package["dependencies"]
                if dep["name"] == MACROS and dep["kind"] is None and not dep["optional"]
                and dep["target"] is None
            ]
            if not macros:
                errors.append("Facade needs a non-optional, untargeted proc-macro dependency")
            features = package["features"]
            if "json" not in features or "json" in features.get("default", []):
                errors.append("JSON must be opt-in: a facade feature absent from the default set")
            if features.get("json") != ["dep:serde_core", "dep:serde_json"]:
                errors.append("Facade JSON serializer must be gated behind the optional dep:serde_core and dep:serde_json features")
            if features.get("tokio") != ["dep:tokio"]:
                errors.append("Facade Tokio integration must be gated behind the optional dep:tokio feature")
            if features.get("tokio-multithread") != ["tokio", "tokio/rt-multi-thread"]:
                errors.append("Facade Tokio multithread opt-in must imply the tokio feature and enable tokio/rt-multi-thread")
            if features.get("signals") != ["dep:ctrlc"]:
                errors.append("Facade signal bridge must be gated behind the optional dep:ctrlc feature")
            if features.get("validation") != ["dep:coconsole-validation", "coconsole-config?/validation"]:
                errors.append("Facade validation support must be gated behind the optional dep:coconsole-validation feature and forward to an enabled config dependency")
            if features.get("config") != ["dep:coconsole-config"]:
                errors.append("Facade configuration support must be gated behind the optional dep:coconsole-config feature")
            if features.get("schema") != ["json"]:
                errors.append("Facade metadata schema must imply the json feature")
            if features.get("daemon") != []:
                errors.append("Facade daemon support must be an empty optional feature")
            if features.get("middleware") != []:
                errors.append("Facade middleware support must be an empty optional feature")
        if name == MACROS and not any("proc-macro" in t["kind"] for t in package["targets"]):
            errors.append("Macro target must be a host proc macro")
    return errors


CORE_CONTRACT_IMPORT = re.compile(
    r"^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+coconsole_core::", re.MULTILINE
)
CORE_CONTRACT_ALLOWED = {"lib.rs", "core_contracts.rs"}


def core_contract_import_errors(src_root):
    """Facade internals reach core contracts only through core_contracts.

    `lib.rs` keeps the public re-exports and the hidden generated-code ABI;
    every other facade module must import via `crate::core_contracts`.
    """
    errors = []
    for path in sorted(src_root.rglob("*.rs")):
        rel = path.relative_to(src_root)
        if rel.name in CORE_CONTRACT_ALLOWED and len(rel.parts) == 1:
            continue
        if CORE_CONTRACT_IMPORT.search(path.read_text()):
            errors.append(
                f"Facade module {rel} imports coconsole_core directly; "
                "use crate::core_contracts instead"
            )
    return errors


QA_ONLY_DEPENDENCIES = {"petgraph", "tokio-util", "loom", "proptest", "trybuild"}


def qa_only_dependency_errors(packages):
    """Ban QA-only crates as normal or build dependencies.

    Strata's allow lists judge workspace crates, and its layer
    deny_normal matches member edges only, so external QA crates
    (petgraph, proptest as a normal dep, ...) need this scan. Dev
    edges remain the sanctioned place for QA crates.
    """
    errors = []
    for package in packages:
        for dep in package["dependencies"]:
            if (dep["kind"] or "normal") != "dev" and dep["name"] in QA_ONLY_DEPENDENCIES:
                errors.append(
                    f"QA-only crate {dep['name']} must not be a normal/build "
                    f"dependency of {package['name']} (dev-dependencies only)"
                )
    return errors


def unwrap_scan_errors(root):
    """No unwrap() in production code.

    expect() with an established invariant is the sanctioned
    alternative (see the coding standard). Clippy's unwrap_used cannot
    express this split cleanly because integration-test helpers sit
    outside #[test] functions, so the checker scans production heads
    directly, skipping doc-comment lines (examples may unwrap) and
    stopping at the first #[cfg(test)] module (the workspace
    convention, shared through support.cfg_test_start).
    """
    errors = []
    for path in sorted((root / "crates").glob("*/src/**/*.rs")):
        if path.name == "tests.rs" or "tests" in path.parts:
            continue
        lines = path.read_text().splitlines()
        for line in lines[: cfg_test_start(lines)]:
            if line.lstrip().startswith("//"):
                continue
            if ".unwrap()" in line:
                errors.append(
                    f"Production source {path.relative_to(root)} uses unwrap(); "
                    "propagate the error or use expect() with an established invariant"
                )
                break
    return errors


def fitness_errors(root, packages):
    """Residual fitness checks not owned by cargo-strata.

    Strata (strata.toml) owns the text forbids (Box::leak, module
    direction scans, sync_only call sites) and the workspace edge
    matrix; the two remaining checks stay separate and this composes
    them. See references/qa-toolchain.md.
    """
    return qa_only_dependency_errors(packages) + unwrap_scan_errors(root)


def cargo(*args):
    return subprocess.check_output(
        ["cargo", *args], cwd=ROOT, text=True
    )


def tree(package, flags):
    lines = cargo("tree", "--locked", "-p", package, "-e", "normal,build",
                  "--prefix", "none", "--format", "{p}", *flags).splitlines()
    return {line.split()[0] for line in lines if line.strip()}


def resolved(core, minimal, default, tokio, multithread, signals, json, validation, config):
    errors = []
    for mode, found, forbidden in [
        ("core", core, CORE_FORBIDDEN | {FACADE}),
        ("minimal facade", minimal, TOKIO | SIGNALS | JSON_SERDE | CONSUMER_FORBIDDEN | {VALIDATION, CONFIG}),
        ("default facade", default, TOKIO | SIGNALS | CONSUMER_FORBIDDEN | {VALIDATION, CONFIG}),
        ("tokio facade", tokio, CONSUMER_FORBIDDEN),
        ("tokio-multithread facade", multithread, CONSUMER_FORBIDDEN),
        ("signals facade", signals, CONSUMER_FORBIDDEN),
        ("json facade", json, CONSUMER_FORBIDDEN),
        ("validation facade", validation, CONSUMER_FORBIDDEN),
        ("config facade", config, CONSUMER_FORBIDDEN),
    ]:
        if matched := found & forbidden:
            errors.append(f"Forbidden {mode} dependencies: {', '.join(sorted(matched))}")
    for mode, found in [("minimal", minimal), ("default", default), ("tokio", tokio), ("tokio-multithread", multithread), ("signals", signals), ("json", json), ("validation", validation), ("config", config)]:
        if MACROS not in found:
            errors.append(f"Facade is missing its proc-macro dependency in {mode} build")
    if not (tokio & TOKIO):
        errors.append("Facade tokio feature resolved no Tokio dependency")
    if not (multithread & TOKIO):
        errors.append("Facade tokio-multithread feature resolved no Tokio dependency")
    if not (signals & SIGNALS):
        errors.append("Facade signals feature resolved no ctrlc dependency")
    if not (json & JSON_SERDE):
        errors.append("Facade json feature resolved no serde_json dependency")
    if not (validation & {VALIDATION}):
        errors.append("Facade validation feature resolved no coconsole-validation dependency")
    if not (config & {CONFIG}):
        errors.append("Facade config feature resolved no coconsole-config dependency")
    return errors


def main():
    packages = json.loads(cargo("metadata", "--locked", "--no-deps", "--format-version", "1"))["packages"]
    errors = declarations(packages)
    root = ROOT
    errors.extend(core_contract_import_errors(root / "crates" / FACADE / "src"))
    errors.extend(fitness_errors(root, packages))
    if not errors:
        errors.extend(resolved(
            tree(CORE, ["--all-features"]),
            tree(FACADE, ["--no-default-features"]),
            tree(FACADE, []),
            tree(FACADE, ["--no-default-features", "--features", "tokio"]),
            tree(FACADE, ["--no-default-features", "--features", "tokio-multithread"]),
            tree(FACADE, ["--no-default-features", "--features", "signals"]),
            tree(FACADE, ["--no-default-features", "--features", "json"]),
            tree(FACADE, ["--no-default-features", "--features", "validation"]),
            tree(FACADE, ["--no-default-features", "--features", "config"]),
        ))
    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    print("Declared crate boundaries, facade core-contract imports, core/minimal/default/tokio/tokio-multithread/signals/json/validation/config dependency paths, and architecture fitness functions passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
