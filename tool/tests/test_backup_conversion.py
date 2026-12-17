"""Regression cases for data-only conversion. These tests need no crypto dependency."""

import json
from pathlib import Path
import runpy
import sqlite3
import unittest


converter = runpy.run_path(str(Path(__file__).parents[1] / "convert-backup.py"))


class BackupConversionTests(unittest.TestCase):
    def test_raw_scale_evidence_must_agree_with_normalized_ohms(self):
        reading = {
            "weight_grams": 58050,
            "raw_impedances": [517.0, 472.0],
            "resistance_ohm": 517.0,
            "algorithm_version": "afu_wl_scale27_bia_v1",
        }
        with self.assertRaises(ValueError):
            converter["normalize_measurement"](
                {"measurement": dict(reading, resistance_ohm=518.0)}
            )
        preview = {"measurement": reading}
        converter["normalize_measurement"](preview)
        self.assertEqual(preview["source"]["extension"], "local-measurement")
        self.assertEqual(reading["algorithm_version"], "segal_bia_v1")
        self.assertEqual(reading["resistance_ohm"], 517.0)
        self.assertNotIn("raw_impedances", reading)

    def test_sent_photos_never_return_to_the_composer(self):
        draft = {
            "photo": "meal.jpg",
            "attachments": ["label.png"],
            "transcript": [{"Owner": {"photo": True, "text": "lunch"}}],
        }
        converter["normalize_capture"](draft)
        self.assertEqual(draft["transcript"][0]["Owner"]["images"], ["meal.jpg"])
        self.assertEqual(draft["attachments"], ["label.png"])
        self.assertNotIn("photo", draft)
        with self.assertRaises(ValueError):
            converter["normalize_capture"]({"legacy_meal": {"id": "not-confirmed"}})

    def open_database(self):
        db = sqlite3.connect(":memory:")
        self.addCleanup(db.close)
        for schema in converter["SCHEMA"]:
            db.executescript(schema.read_text())
        return db

    def test_removing_a_retired_preference_preserves_the_composer_and_byte_budget(self):
        db = self.open_database()
        old = '{"text":"散步","workspace":{"muted_until":"2026-10-01"}}'
        db.execute(
            "INSERT INTO assistant_sessions VALUES('topic',1,1,'title','idle',?)",
            (len(old.encode()) + 10,),
        )
        db.execute("INSERT INTO assistant_composers VALUES('topic',?)", (old,))
        converter["normalize_rows"](db)
        (body,) = db.execute("SELECT body FROM assistant_composers").fetchone()
        self.assertEqual(json.loads(body), {"text": "散步", "workspace": {}})
        self.assertEqual(
            db.execute("SELECT stored_bytes FROM assistant_sessions").fetchone(),
            (len(body.encode()) + 10,),
        )

    def test_review_links_and_checkpoints_are_converted_only_offline(self):
        db = self.open_database()
        old = json.dumps({"workspace": {
            "plan": {"done": 1, "drill_down": True, "basis": {"category": "支出:餐饮", "revision": [7] * 32}},
            "routines": [{"drill_down": False, "basis": None}],
        }})
        db.execute("INSERT INTO assistant_sessions VALUES('topic',1,1,'title','idle',?)", (len(old.encode()),))
        db.execute("INSERT INTO assistant_composers VALUES('topic',?)", (old,))
        converter["normalize_rows"](db)
        (body,) = db.execute("SELECT body FROM assistant_composers").fetchone()
        workspace = json.loads(body)["workspace"]
        self.assertEqual(workspace["routines"], [{"links": [], "checkpoints": []}])
        plan = workspace["plan"]
        self.assertEqual(plan["done"], 1)
        self.assertEqual(plan["links"], [{"from": "category", "step": "merchant", "when": "top"}])
        self.assertEqual(plan["checkpoints"][0]["leader"], {"Category": "支出:餐饮"})
        self.assertEqual(plan["checkpoints"][0]["revision"], [7] * 32)
        self.assertEqual(db.execute("SELECT stored_bytes FROM assistant_sessions").fetchone()[0], len(body.encode()))
        with self.assertRaisesRegex(ValueError, "冲突"):
            converter["normalize_plan"]({"links": [], "drill_down": True})

    def test_old_proposals_and_raw_imports_require_owner_resolution(self):
        db = self.open_database()
        for kind in ("capture", "records", "extension"):
            db.execute(
                "INSERT INTO assistant_proposals VALUES ('topic', 0, ?)",
                (json.dumps({"kind": {"kind": kind}}),),
            )
            with self.assertRaisesRegex(ValueError, "提案"):
                converter["normalize_rows"](db)
            db.execute("DELETE FROM assistant_proposals")
        db.execute(
            "INSERT INTO finance_import_drafts(singleton, body) VALUES(1, ?)",
            (json.dumps({"text": "unparsed"}),),
        )
        with self.assertRaisesRegex(ValueError, "账单"):
            converter["normalize_rows"](db)


if __name__ == "__main__":
    unittest.main()
