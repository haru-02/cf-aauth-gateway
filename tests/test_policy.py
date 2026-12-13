"""Exercise the shipped D1 statements against SQLite with a controlled clock."""

import sqlite3
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
QUERIES = [
    (ROOT / "src" / "policy" / f"{name}.sql").read_text()
    for name in ("register", "reset", "count", "decision")
]


class RegistryTest(unittest.TestCase):
    def setUp(self):
        self.db = sqlite3.connect(":memory:")
        self.addCleanup(self.db.close)
        self.db.executescript((ROOT / "migrations/0001_create_agents.sql").read_text())

    def read(self, now, subject="first", issuer="demo"):
        with self.db:
            for query in QUERIES:
                cursor = self.db.execute(query, {"1": issuer, "2": subject, "3": now})
            row = cursor.fetchone()
        return row[1:] if row else (429, 60)

    def burst(self, now):
        return [self.read(now)[0] for _ in range(7)]

    def test_cooldown_and_retry_after(self):
        for _ in range(3):
            self.assertEqual(self.read(100)[0], 200)
        self.assertEqual(self.read(159), (429, 1))
        self.assertEqual(self.read(160)[0], 200)

    def test_suspension_and_second_episode(self):
        self.assertEqual(self.burst(100), [200, 200, 200, 429, 429, 429, 403])
        self.assertEqual(self.read(699)[0], 403)
        self.assertEqual(self.read(699, "second")[0], 200)
        self.assertEqual(self.burst(700), [200, 200, 200, 429, 429, 429, 403])
        self.assertEqual(self.read(1300)[0], 403)

    def test_24_hour_boundary_starts_a_new_episode(self):
        self.burst(100)
        self.assertEqual(self.burst(100 + 86400)[-1], 403)
        self.assertEqual(self.read(100 + 86400 + 600)[0], 200)

    def test_provider_cap_rolls_independently_of_read_quota(self):
        for i in range(10):
            self.assertEqual(self.read(100 + i, str(i))[0], 200)
        self.assertEqual(self.read(159, "new"), (429, 60))
        self.assertEqual(self.read(159, "0")[0], 200)
        self.assertEqual(self.read(159, "new", "second-provider")[0], 200)
        self.assertEqual(self.read(160, "new")[0], 200)


if __name__ == "__main__":
    unittest.main()
