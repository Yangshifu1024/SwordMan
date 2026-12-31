"""压测验收使用原始延迟和流量，逻辑频率沿用压测报告的一位小数。"""
from pathlib import Path
import runpy
import unittest

scale = runpy.run_path(str(Path(__file__).with_name("test-scale.py")))
validate = scale["validate"]
observed_rate = scale["observed_rate"]


class TestScaleGates(unittest.TestCase):
    def test_tick_clock_uses_matching_frame_boundaries(self):
        self.assertEqual(observed_rate(1800, 30., 30.04, 30), 60.)
        with self.assertRaises(RuntimeError):
            validate([.025] * 100, observed_rate(1800, 30.04, 30., 30), 9000)
        for span, elapsed in [(29.99, 30.), (30., 29.99)]:
            with self.assertRaises(RuntimeError):
                observed_rate(1800, span, elapsed, 30)

    def test_inclusive_limits(self):
        validate([.1] * 99 + [.15], 60., 25000)

    def test_checks_both_tails_before_rounding(self):
        for data in [[.100001] * 100, [.09] * 99 + [.150001]]:
            with self.assertRaises(RuntimeError):
                validate(data, 60., 10000)

    def test_reject_slow_server_and_bandwidth_overflow(self):
        for hz, down in [(59.9, 12000), (60., 25000.01)]:
            with self.assertRaises(RuntimeError):
                validate([.025] * 100, hz, down)


if __name__ == "__main__":
    unittest.main()
