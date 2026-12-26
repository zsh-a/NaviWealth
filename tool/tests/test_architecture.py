"""Check dependency direction and test discovery after client module moves."""
from pathlib import Path
import re
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]
APP = ROOT / "apps/nsh-client"


class ArchitectureTests(unittest.TestCase):
    def test_domain_dependencies_are_neutral(self):
        for name in ("navi-finance", "navi-health", "navi-storage"):
            manifest = ROOT / "crates" / name / "Cargo.toml"
            package = tomllib.loads(manifest.read_text())
            for alias, dependency in package["dependencies"].items():
                if isinstance(dependency, dict) and "path" in dependency:
                    with self.subTest(crate=name, dependency=alias):
                        self.assertEqual((manifest.parent / dependency["path"]).resolve(),
                                         ROOT / "crates/navi-storage")

    def test_business_modules_do_not_open_pages(self):
        # Test probes may mount screens to observe native behavior.
        for area in ("features", "infrastructure", "platform"):
            for path in (APP / "src" / area).rglob("*.rs"):
                if "ui" in path.parts or path.name in {"ui.rs", "tests.rs"}:
                    continue
                code = path.read_text().partition("#[cfg(test)]\nmod tests {")[0]
                with self.subTest(source=path.relative_to(APP)):
                    self.assertNotRegex(code, r"\b(?:shell|ui)::|::(?:shell|ui)\b")

    def test_storage_does_not_know_who_uses_it(self):
        # Modules describe their rows in a Store; app/stores.rs lists them.
        for path in (APP / "src/infrastructure").rglob("*.rs"):
            if path.name == "tests.rs":
                continue
            code = path.read_text().partition("#[cfg(test)]\nmod tests {")[0]
            with self.subTest(source=path.relative_to(APP)):
                self.assertNotRegex(code, r"\b(?:features|extension_host)::")

    def test_persistent_client_tables_are_created_by_migrations(self):
        # Lazy DDL bypasses the fresh-database inventory in app/stores.rs.
        for path in (APP / "src").rglob("*.rs"):
            if path.name == "tests.rs":
                continue
            code = path.read_text().partition("#[cfg(test)]\nmod tests {")[0]
            with self.subTest(source=path.relative_to(APP)):
                self.assertNotRegex(code, r"(?i)\bCREATE\s+TABLE\s+")

    def test_domain_tables_are_only_reached_through_their_crate(self):
        tables = ("weights", "weight_revisions", "body_metrics", "scale_measurements", "scale_drafts",
                  "wearable_days", "saved_meals", "watchlist", "investment_notes")
        access = re.compile(rf"\b(?:INTO|UPDATE|FROM|JOIN)\s+(?:{'|'.join(tables)})\b")
        for path in (APP / "src").rglob("*.rs"):
            if path.name == "tests.rs":
                continue
            code = path.read_text().partition("#[cfg(test)]\nmod tests {")[0]
            with self.subTest(source=path.relative_to(APP)):
                self.assertNotRegex(code, access)

    def test_shared_interface_does_not_know_features(self):
        for path in [*(APP / "src/ui").rglob("*.rs"), APP / "src/appearance.rs"]:
            with self.subTest(source=path.relative_to(APP)):
                self.assertNotRegex(path.read_text(), r"\bfeatures::")

    def test_flow_groups_are_linked(self):
        tests = APP / "tests"
        for group in tests.glob("*/mod.rs"):
            if group.parent.name == "common":
                continue
            with self.subTest(group=group.parent.name):
                binary = "extension_flows" if group.parent.name == "packages" else "headless"
                self.assertIn(f"mod {group.parent.name};", (tests / f"{binary}.rs").read_text())
                linked = set(re.findall(r"^mod (\w+);", group.read_text(), re.M))
                files = {p.stem for p in group.parent.glob("*.rs") if p != group}
                self.assertEqual(linked, files)
