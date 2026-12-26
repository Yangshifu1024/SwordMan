#!/usr/bin/env python3
"""Check the leader-trace report with synthetic application frames."""
import csv
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

REPORT = Path(__file__).with_name('perf-report.py')


class TestLeader(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def trace(self, scenes=12, changes=None):
        path = self.root / f'{len(list(self.root.iterdir()))}.csv'
        with path.open('w', newline='') as f:
            writer = None
            for scene in range(scenes):
                for frame, interval in enumerate([16668, 16667, 8000, 12000]):
                    row = dict(scene=f'S{scene}', frame=frame, tick=frame * 84,
                               event='fight' if frame else 'entry', focused=1, width=960,
                               height=540, fps=90, vsync='Fifo', aa='Msaa4', shadows='High',
                               offscreen=0, main_us=2000, interval_us=interval)
                    if not writer:
                        writer = csv.DictWriter(f, row.keys())
                        writer.writeheader()
                    row.update((changes or {}).get((scene, frame), {}))
                    writer.writerow(row)
        return path

    def report(self, *paths):
        return subprocess.run([sys.executable, REPORT, '--leader', *paths],
                              capture_output=True, text=True)

    def test_separate_entry_second_and_combat_across_runs(self):
        result = self.report(self.trace(), self.trace(changes={
            (0, 1): dict(interval_us=16669), (0, 3): dict(interval_us=18000)}))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines()[2].split(),
                         ['S0', '2', '16.668', '2.000', '16.668', '15.000', '2/1/1'])
        self.assertIn('96 frames, slow entry/second/rest: 24/1/1', result.stdout)

    def test_warn_on_lost_focus(self):
        result = self.report(self.trace(changes={(0, 1): dict(focused=0)}))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('without focus', result.stderr)

    def test_current_seventeen_regions(self):
        result = self.report(self.trace(scenes=17))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('68 frames, slow entry/second/rest: 17/0/0', result.stdout)

    def test_reject_missing_scene(self):
        self.assertIn('twelve scenes', self.report(self.trace(scenes=11)).stderr)

    def test_reject_partial_or_repeated_frames(self):
        for field in [dict(frame=2), dict(tick=251)]:
            with self.subTest(field=field):
                path = self.trace(changes={(2, 3): field})
                self.assertIn('incomplete or repeated', self.report(path).stderr)

    def test_reject_mixed_quality(self):
        path = self.trace(changes={(1, 0): dict(aa='Off')})
        self.assertIn('quality settings', self.report(self.trace(), path).stderr)


if __name__ == '__main__':
    unittest.main()
