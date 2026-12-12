"""Contract checks for the Semgrep, SonarQube, and Codecov integration."""

import json
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # Python 3.10 fallback.
    try:
        import tomli as tomllib
    except ModuleNotFoundError:
        tomllib = None

try:
    import yaml
except ImportError:
    yaml = None

ROOT = Path(__file__).resolve().parents[1]


class SemgrepTests(unittest.TestCase):
    @unittest.skipUnless(yaml is not None, "PyYAML is not installed")
    def test_rules_ignore_and_ci_job(self):
        rules = {
            r["id"]: r
            for r in yaml.safe_load((ROOT / ".semgrep.yml").read_text())["rules"]
        }
        for rule_id in (
            "coconsole.rust.no-unsafe-blocks",
            "coconsole.rust.no-dbg-macro",
            "coconsole.rust.no-todo-macros",
        ):
            self.assertEqual("ERROR", rules[rule_id]["severity"])
        ignore = (ROOT / ".semgrepignore").read_text()
        self.assertIn("target/", ignore)
        self.assertIn("crates/coconsole-macros/tests/fixtures/", ignore)
        ci = yaml.safe_load((ROOT / ".github/workflows/ci.yml").read_text())
        job = ci["jobs"]["semgrep"]
        self.assertEqual({"contents": "read"}, job["permissions"])
        self.assertIn("timeout-minutes", job)
        self.assertIn("sha256:", job["container"]["image"])
        self.assertIn("semgrep", ci["jobs"]["gate"]["needs"])
        self.assertIn("security", ci["jobs"]["changes"]["outputs"])

    @unittest.skipUnless(shutil.which("semgrep"), "semgrep is not installed")
    def test_local_rules_fire_on_high_risk_probe(self):
        probe = textwrap.dedent("""
            fn a() { let x = unsafe { std::ptr::read(1 as *const u32) }; x; }
            fn b() { dbg!(1); }
            fn c() { todo!() }
        """)
        with tempfile.NamedTemporaryFile("w", suffix=".rs") as handle:
            handle.write(probe)
            handle.flush()
            out = subprocess.run(
                [
                    "semgrep",
                    "scan",
                    "--config",
                    str(ROOT / ".semgrep.yml"),
                    "--metrics=off",
                    "--json",
                    handle.name,
                ],
                capture_output=True,
                text=True,
                check=False,
            )
        ids = {r["check_id"] for r in json.loads(out.stdout)["results"]}
        self.assertEqual(
            {
                "coconsole.rust.no-unsafe-blocks",
                "coconsole.rust.no-dbg-macro",
                "coconsole.rust.no-todo-macros",
            },
            ids,
        )


class SonarTests(unittest.TestCase):
    @unittest.skipUnless(tomllib is not None, "tomllib/tomli is not installed")
    def test_metadata_holds_no_credentials(self):
        sonar = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"][
            "metadata"
        ]["sonar"]
        self.assertEqual("ailuracollective_coconsole", sonar["project-key"])
        self.assertEqual(["crates"], sonar["sources"])
        self.assertFalse([k for k in sonar if "host" in k or "token" in k])

    def test_sonar_runs_locally_only(self):
        # No CI workflow and no server instance yet: analysis is a
        # local-only dry run (see docs/quality.md). The metadata
        # table stays so an instance can be pointed at later.
        self.assertFalse((ROOT / ".github/workflows/sonarqube.yml").exists())
        makefile = (ROOT / "Makefile").read_text()
        self.assertIn("sonar-dry-run:", makefile)
        self.assertIn("cargo sonar-scanner --dry-run", makefile)


class CodecovTests(unittest.TestCase):
    @unittest.skipUnless(yaml is not None, "PyYAML is not installed")
    def test_coverage_job_uploads_lcov_to_codecov_pinned(self):
        qa = yaml.safe_load((ROOT / ".github/workflows/qa.yml").read_text())
        job = qa["jobs"]["coverage"]
        # Upload stays in the scheduled tier: never on pull requests.
        self.assertIn("pull_request", job["if"])
        uploads = [
            step
            for step in job["steps"]
            if str(step.get("uses", "")).startswith("codecov/codecov-action@")
        ]
        self.assertEqual(1, len(uploads))
        upload = uploads[0]
        # SHA-pinned like the other third-party actions in this repo.
        pin = upload["uses"].split("@", 1)[1]
        self.assertEqual(40, len(pin))
        self.assertTrue(all(c in "0123456789abcdef" for c in pin))
        with_ = upload["with"]
        self.assertEqual("${{ secrets.CODECOV_TOKEN }}", with_["token"])
        self.assertEqual("./coverage.lcov", with_["files"])
        self.assertIs(with_["fail_ci_if_error"], True)

    @unittest.skipUnless(yaml is not None, "PyYAML is not installed")
    def test_codecov_config_has_no_thresholds_yet(self):
        config = yaml.safe_load((ROOT / "codecov.yml").read_text())
        # Baseline first, thresholds later (references/qa-toolchain.md):
        # the config must not grow status gates before several weekly
        # cycles show variance.
        self.assertNotIn("status", config.get("coverage", {}))


if __name__ == "__main__":
    unittest.main()
