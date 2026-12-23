#!/usr/bin/env python3
"""Synthetic time and attribution tests for the macOS presentation reader."""
import csv
import tempfile
import unittest
from pathlib import Path
from screen import read_screen


class Presentation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.trace = self.root / 'metal-present.csv'
        (self.root / 'frames.csv').write_text(
            'warm,focused,interval_us\n1,1,20000\n0,1,15000\n0,1,15000\n')
        self.rows = [
            [18, 0, 1, 0.980, 0.990, 'displayed', 1., 1.03],
            [18, 0, 2, 0.990, 1.001, 'displayed', 1., 1.03],
            [18, 0, 3, 1.001, 1.011, 'displayed', 1., 1.03],
            [18, 0, 4, 1.004, 0., 'dropped', 1., 1.03],
            [18, 0, 5, 1.011, 1.024, 'displayed', 1., 1.03],
            [18, 0, 6, 1.028, 1.035, 'displayed', 1., 1.03],
        ]
        (self.root / 'game.log').write_text(f'Metal presentation PID 18, 6 submissions, {self.trace}\n')

    def capture(self):
        with self.trace.open('w', newline='') as dest:
            dest.write('pid,surface,drawable_id,submitted_s,presented_s,status,start_s,end_s\n')
            csv.writer(dest).writerows(self.rows)
        return read_screen(self.root)

    def test_display_window_is_independent_of_submission_time(self):
        data = self.capture()
        self.assertEqual(data['screen_us'], [10000., 13000.])
        self.assertEqual(data['metal']['dropped_submissions'], 1)
        self.assertEqual(data['metal']['displayed'], 3)

    def test_missing_is_not_a_drop(self):
        self.rows[3][5] = 'missing'
        with self.assertRaisesRegex(ValueError, 'incomplete callbacks'):
            self.capture()

    def test_reject_mixed_sources(self):
        for col, bad in [(0, 33), (1, 2), (2, 1), (4, 1.001), (6, 2.)]:
            value = self.rows[2][col]
            self.rows[2][col] = bad
            with self.assertRaises(ValueError):
                self.capture()
            self.rows[2][col] = value

    def test_reject_unrelated_measurement(self):
        for row in self.rows:
            row[-1] += 1
        with self.assertRaisesRegex(ValueError, 'durations differ'):
            self.capture()


if __name__ == '__main__':
    unittest.main()
