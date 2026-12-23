#!/usr/bin/env python3
"""Synthetic time and attribution tests for the macOS presentation reader."""
import csv
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from screen import Drawing, read_screen
from cadence import cadence


class Cadence(unittest.TestCase):
    def test_refresh_slack_and_compensation_ignore_ambiguous_and_dropped_draws(self):
        def draw(t, ready=0.99):
            return Drawing('complete', 0.98, 0.98, ready, ready, t)
        rows = [draw(0), draw(1.), draw(1.02, 1.009), draw(1.03),
                draw(1.05), draw(1.05), draw(1.07, 1.061), draw(1.08)]
        result = cadence(rows, 1., 1.08, 100, [20000, 10000, 20000, 20000])
        self.assertEqual(result['late'], 3)
        self.assertEqual(result['unknown'], 1)
        self.assertEqual(result['ready_by_refresh'], 1)
        self.assertEqual(result['followed_by_one'], 1)
        self.assertEqual(result['slack_us']['p50'], -1000.)
        with self.assertRaises(ValueError):
            cadence(rows, 1., 1.08, 100, [20000])

    def test_no_overruns_produces_no_slack_sample(self):
        rows = [Drawing('complete', 1., 1., 1., 1., t) for t in [1., 1.01]]
        self.assertIsNone(cadence(rows, 1., 1.02, 144, [10000])['slack_us'])
        with self.assertRaises(ValueError):
            cadence(rows, 1., 1.02, None, [10000])


class Presentation(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.trace = self.root / 'metal-present.csv'
        self.header = 'pid,surface,drawable_id,submitted_s,presented_s,status,start_s,end_s'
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

    def capture(self, **kwargs):
        with self.trace.open('w', newline='') as dest:
            dest.write(self.header + '\n')
            csv.writer(dest).writerows(self.rows)
        return read_screen(self.root, **kwargs)

    def add_gpu(self):
        self.header += (',gpu_submit_s,gpu_start_s,gpu_end_s,gpu_submits,'
                        'gpu_buffers,gpu_callbacks,gpu_timed,gpu_status')
        for row in self.rows:
            request = row[3]
            row.extend([request - .001, request - .0005, request + .001, 2, 3, 3, 3, 'complete'])

    def test_display_window_is_independent_of_submission_time(self):
        data = self.capture()
        self.assertNotIn('gpu', data)
        self.assertEqual(data['screen_us'], [10000., 13000.])
        self.assertEqual(data['metal']['dropped_submissions'], 1)
        self.assertEqual(data['metal']['displayed'], 3)

    def test_gpu_window_dropped_and_warmup_crossings(self):
        before = self.capture()
        self.add_gpu()
        self.rows[1][8:11] = [.98, .981, .988]  # GPU finished before HAL present
        self.rows[3][8:11] = [.995, .996, 1.023]  # skipped, don't count towards display
        self.rows[5][8:] = [0] * 7 + ['untracked']  # displayed after the end
        data = self.capture()
        gpu = data.pop('gpu')
        self.assertEqual(data, before)
        self.assertEqual(gpu['submitted']['count'], 4)
        self.assertEqual(gpu['submitted']['untracked'], 1)
        self.assertEqual(gpu['dropped']['span_us']['p95'], 27000)
        self.assertEqual(gpu['displayed']['complete'], 3)
        self.assertEqual(gpu['displayed']['span_us'], dict(p50=1500, p95=7000, p99=7000))
        self.assertEqual(gpu['displayed']['end_to_display_us']['p95'], 13000)
        self.assertEqual(gpu['displayed']['ready_to_display_us']['p95'], 12000)
        self.assertEqual(gpu['screen_p95_us'], 13000)
        self.assertEqual(gpu['p95_tail']['count'], 1)
        self.assertEqual(gpu['over_budget']['count'], 0)
        self.assertIsNone(gpu['over_budget']['span_us'])

    def test_late_display_partitions_use_the_same_drawable(self):
        self.rows[2][4] = 1.021  # 1.001 + 20ms, budget deadline at 1.017667
        self.rows[3][3] = 1.019
        self.rows[4][3] = 1.020
        self.add_gpu()
        for request, submit, start, end, cause, pending in (
                (1.012, 1.010, 1.011, 1.018, 'gpu_only_late', 'within_span'),
                (1.012, 1.010, 1.018, 1.019, 'gpu_only_late', 'not_started'),
                (1.019, 1.018, 1.019, 1.020, 'both_late', 'not_submitted'),
                (1.018, 1.010, 1.011, 1.014, 'request_only_late', None),
                (1.017667, 1.010, 1.011, 1.017667, 'both_in_time', None),
        ):
            with self.subTest(cause=cause, pending=pending):
                self.rows[2][3] = request
                self.rows[2][8:11] = [submit, start, end]
                gpu = self.capture()['gpu']
                slow = gpu['over_budget']
                self.assertEqual(slow, gpu['p95_tail'])
                self.assertEqual(slow['deadline'][cause], 1)
                self.assertEqual(sum(slow['deadline'].values()), 1)
                self.assertEqual(sum(slow['gpu_pending'].values()), int(bool(pending)))
                if pending:
                    self.assertEqual(slow['gpu_pending'][pending], 1)

    def test_incomplete_timings_never_infer_slow_gpu_or_compositor(self):
        self.rows[2][4] = 1.021
        self.add_gpu()
        self.rows[1][8:] = [0] * 7 + ['untracked']
        self.rows[2][8:] = [1., 1.001, 1.002, 2, 3, 1, 1, 'missing']
        self.rows[4][8:] = [1.01, 0, 0, 1, 1, 1, 0, 'invalid']
        data = self.capture()
        self.assertEqual(data['screen_us'], [20000, 3000])
        gpu = data['gpu']
        self.assertEqual(gpu['over_budget']['deadline']['unknown'], 1)
        self.assertIsNone(gpu['displayed']['span_us'])
        for state in ('missing', 'invalid', 'untracked'):
            self.assertEqual(gpu['displayed'][state], 1)

    def test_gpu_completion_after_display_cannot_create_a_negative_wait(self):
        self.add_gpu()
        self.rows[4][10] = 1.025
        tail = self.capture()['gpu']['p95_tail']
        self.assertEqual(tail['clock_conflict'], 1)
        self.assertEqual(tail['deadline']['unknown'], 1)
        self.assertIsNone(tail['ready_to_display_us'])

    def test_simultaneous_presents_require_explicit_cli_opt_in(self):
        self.rows[2][4] = self.rows[4][4]
        with self.assertRaisesRegex(ValueError, 'duplicate display timestamps'):
            self.capture()
        cmd = [sys.executable, '-B', str(Path(__file__).with_name('screen.py')), str(self.root)]
        for flags in ([], ['--coal']):
            self.assertNotEqual(subprocess.run(cmd + flags, capture_output=True).returncode, 0)
        data = json.loads(subprocess.check_output(cmd + ['--coalesced']))
        self.assertEqual(data['screen_us'], [23000])
        self.assertNotIn('gpu', data)
        metal = data['metal']
        self.assertTrue(metal['coalesced'])
        self.assertEqual(metal['displayed'], 2)
        self.assertEqual(metal['display_callbacks'], 3)
        self.assertEqual(metal['duplicate_callbacks'], 1)
        self.assertEqual(metal['coalesced_timestamps'], 1)
        self.assertEqual(metal['dropped_submissions'], 1)

    def test_simultaneous_callbacks_have_no_attributable_gpu_timeline(self):
        self.rows[2][4] = self.rows[4][4]
        self.add_gpu()
        gpu = self.capture(coalesced=True)['gpu']
        self.assertEqual(gpu['displayed']['count'], 2)
        self.assertEqual(gpu['displayed']['complete'], 1)
        self.assertEqual(gpu['displayed']['coalesced'], 1)
        self.assertEqual(gpu['submitted']['coalesced'], 2)
        late = gpu['over_budget']
        self.assertEqual(late, gpu['p95_tail'])
        self.assertEqual(late['count'], 1)
        self.assertEqual(late['deadline']['unknown'], 1)
        self.assertIsNone(late['span_us'])
        self.assertIsNone(late['ready_to_display_us'])
        self.assertEqual(sum(late['gpu_pending'].values()), 0)

    def test_warmup_triplet_is_one_boundary_for_next_display(self):
        self.rows[1][4] = self.rows[2][4] = 1.012
        self.rows[3][4:6] = [1.012, 'displayed']
        self.rows[0][4] = self.rows[5][4]  # Duplicate outside the sample.
        self.add_gpu()
        data = self.capture(coalesced=True)
        self.assertEqual(data['screen_us'], [12000])
        self.assertEqual(data['metal']['display_callbacks'], 4)
        self.assertEqual(data['metal']['duplicate_callbacks'], 2)
        self.assertEqual(data['metal']['coalesced_timestamps'], 1)
        self.assertEqual(data['gpu']['submitted']['coalesced'], 2)
        self.assertEqual(data['gpu']['p95_tail']['complete'], 1)
        self.assertEqual(data['gpu']['p95_tail']['deadline']['both_in_time'], 1)

    def test_shared_timestamp_keeps_clock_conflict_from_either_member(self):
        self.rows[2][4] = self.rows[4][4]
        self.add_gpu()
        for i in (2, 4):
            value = self.rows[i][10]
            self.rows[i][10] = 1.025
            gpu = self.capture(coalesced=True)['gpu']
            self.assertEqual(gpu['displayed']['clock_conflict'], 1)
            self.assertEqual(gpu['submitted']['clock_conflict'], 1)
            self.assertEqual(gpu['over_budget']['clock_conflict'], 1)
            self.assertEqual(gpu['over_budget']['deadline']['unknown'], 1)
            self.assertIsNone(gpu['over_budget']['end_to_display_us'])
            self.rows[i][10] = value
        self.rows[2][13] = 2
        with self.assertRaisesRegex(ValueError, 'inconsistent GPU callbacks'):
            self.capture(coalesced=True)

    def test_coalescing_keeps_other_validation_and_requires_two_unique_times(self):
        self.rows[2][4] = self.rows[4][4]
        self.rows[3][5] = 'missing'
        with self.assertRaisesRegex(ValueError, 'incomplete callbacks'):
            self.capture(coalesced=True)
        self.rows[3][5] = 'dropped'
        self.rows[1][4] = self.rows[4][4]
        with self.assertRaisesRegex(ValueError, 'too few Metal presentations'):
            self.capture(coalesced=True)

    def test_reject_partial_gpu_schema_and_mislabelled_complete_drawables(self):
        self.add_gpu()
        for col, bad in [(8, float('nan')), (9, .998), (10, 1.), (11, 4), (12, 0),
                         (13, 2), (14, 2), (15, 'missing'), (15, 'unknown')]:
            with self.subTest(col=col, bad=bad):
                value = self.rows[2][col]
                self.rows[2][col] = bad
                with self.assertRaises(ValueError):
                    self.capture()
                self.rows[2][col] = value
        self.header = self.header.replace('gpu_start_s', 'wrong_start')
        with self.assertRaisesRegex(ValueError, 'partial GPU schema'):
            self.capture()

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
