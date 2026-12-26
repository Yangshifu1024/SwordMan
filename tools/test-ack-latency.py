"""验证确认耗时关联与压测器保留的下一轮输入数据。"""
import contextlib
import io
import json
import os
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

from scale_workload import Workload

summarize = runpy.run_path(str(Path(__file__).with_name("analyze-acks.py")))["summarize"]


class TestLatency(unittest.TestCase):
    def test_match_epoch_and_frame_and_exclude_own_work(self):
        records = io.StringIO(
            "actor,epoch,sequence,tick,sent_us,received_us,ack_us,processed_us\n"
            "2,1,7,13,0,16000,17000,27000\n"
            "1,2,7,13,0,31000,32000,99000\n"
        )
        logs = io.StringIO(
            "ack_input 2000 12 1:2:7 2:1:7\n"
            "ack_step 13 3000 5000 5100 2 0 0\n"
            "ack_store 5500 10000 0 2\n"
            "ack_publish 1 2 7 13 11000\n"
            "ack_publish 2 1 7 13 11000\n"
            "ack_send 1 2 7 13 1000 12000 13000 14000\n"
            "ack_send 2 1 7 13 1000 12000 13000 15000\n"
            "ack_send 1 1 7 13 1000 12000 13000 28000\n"
            "ack_send 1 2 7 14 1000 12000 13000 29000\n"
        )
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            summarize(records, logs)
        for metric in ["端到端 32.00 ms", "服务端 13.00 ms", "发出至读帧 17.00 ms",
                       "其他连接处理占 10.00 ms", "快照等待发布 6.00 ms", "重叠 4.50 ms"]:
            self.assertIn(metric, out.getvalue())

    @patch.dict(os.environ, MYSQL_HOST="127.0.0.1")
    @patch.object(Workload, "sql", return_value="0")
    def test_retain_live_targets_and_trade_fields(self, _sql):
        mixed = Workload("mixed", "empty_test")
        raid = Workload("raid", "empty_test")
        mobs = [{"hp": 0, "pos": [1, 0, 1]}, {"hp": 5, "pos": [2, 0, 1]}]
        state = [{"bag": {"gold": 101}}, {}, {"center": [1, 0, 1]}, {}, [], mobs,
                 {"name": "乙", "nonce": 2, "hosting": False, "messages": []}]
        for work in (mixed, raid):
            work.observe(0, state)
            intent = work.message(0, 7, 1, {})
            self.assertEqual((intent["axis"], intent["pressed"], intent["held"]), ([1, 0], 1, 1))
            self.assertIn(0, work.pickups)
        for i in (90, 91):
            mixed.observe(i, state)
        offer = mixed.message(90, 7, 0, {"epoch": 1})
        nonce, action = json.loads(offer["data"])["Social"]["Market"]
        self.assertEqual((nonce, action["Offer"]["to"]), (2, "乙"))
        self.assertEqual(mixed.traders[91][2]["gold"], 101)


if __name__ == "__main__":
    unittest.main()
