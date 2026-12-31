"""校验存档分段计时、样本筛选与重试处理。"""
import io
from pathlib import Path
import runpy
import unittest

analysis = runpy.run_path(str(Path(__file__).with_name("analyze-stores.py")))
parse, window = analysis["parse"], analysis["window"]


class TestStoreLatency(unittest.TestCase):
    def test_wait_and_commit_stay_separate_and_sum_to_job(self):
        records = [
            "tx_trace 100 hot 2 1 run=104 acquire=110 begin=120 build_select=125 select=250 "
            "build_update=255 update=260 commit=461 done=470",
            "ack_store 100 500 0 2",
        ]
        rows, skipped = parse(records)
        self.assertFalse(skipped)
        row, = rows
        self.assertEqual((row["select"], row["commit"], row["notify"]), (125, 201, 30))
        self.assertEqual(row["total"], 400)
        self.assertEqual(sum(row.get(k, 0) for k in analysis["PHASES"] if k != "total"), 400)

    def test_autocommit_distinguishes_partial_verification(self):
        records = [
            "tx_trace 100 simple 8 1 run=102 acquire=105 build_update=110 commit=152 verify=168 done=169",
            "ack_store 100 173 0 2",
        ]
        rows, skipped = parse(records)
        self.assertFalse(skipped)
        row, = rows
        self.assertEqual((row["commit"], row["verify"], row["total"]), (42, 16, 73))
        self.assertNotIn("begin", row)

    def test_exclude_failures_retries_and_partial_logs(self):
        rows, skipped = parse([
            "tx_trace 11 full 1 1 run=12 retry=13 backoff=14 commit=15 done=16",
            "ack_store 11 17 0 1",
            "tx_trace 20 simple 4 0 run=21 done=22",
            "ack_store 20 23 0 1",
            "ack_store 32 100 1 0",
        ])
        self.assertFalse(rows)
        self.assertEqual(skipped, {"失败": 1, "重试": 1, "缺失配对": 1})

    def test_window_uses_job_start_and_permits_directory_without_commit(self):
        bounds = window(io.StringIO("sent_us,ack_us\n150,600\n100,400\n"))
        rows, skipped = parse([
            "ack_store 90 110 0 0",
            "tx_trace 600 directory 0 1 run=601 directory=660 done=661",
            "ack_store 600 670 1 0",
        ], bounds)
        self.assertFalse(skipped)
        self.assertEqual(rows[0]["directory"], 59)
        self.assertNotIn("commit", rows[0])

    def test_reject_out_of_order_timestamps(self):
        with self.assertRaises(ValueError):
            parse(["tx_trace 100 simple 1 1 run=110 begin=120 commit=115 done=140",
                   "ack_store 100 150 1 0"])


if __name__ == "__main__":
    unittest.main()
