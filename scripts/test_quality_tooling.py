"""Contract checks for the Semgrep and SonarQube integration (S1-S3)."""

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

    @unittest.skipUnless(yaml is not None, "PyYAML is not installed")
    def test_workflow_is_push_only_and_pinned(self):
        text = (ROOT / ".github/workflows/sonarqube.yml").read_text()
        workflow = yaml.safe_load(text)
        self.assertEqual({"push", "workflow_dispatch"}, set(workflow["on"]))
        self.assertIn(
            "cargo install cargo-sonar-scanner --version 1.1.0 --locked", text
        )
        self.assertIn("sonar-scanner-1.1.0", text)
        job = workflow["jobs"]["sonar-analyze"]
        self.assertIn("timeout-minutes", job)
        self.assertFalse(job["steps"][0]["with"]["persist-credentials"])


if __name__ == "__main__":
    unittest.main()
