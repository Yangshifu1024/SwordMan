#!/usr/bin/env python3
"""Exercise capacity-report.py using tiny synthetic runs, never real benchmark data."""
import csv
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

REPORT = Path(__file__).with_name('capacity-report.py')
COLUMNS = ('frame,warm,focused,width,height,fps,vsync,aa,shadows,requested,alive,'
           'engaged,visible,attacking,hero_hits,enemy_hits,out_damage,in_damage,'
           'deaths,steps,meshes,triangles,main_us,render_seq,render_us,pipeline_us,'
           'surface_us,graph_us,present_us,interval_us').split(',')


class TestCapacity(unittest.TestCase):
    def setUp(self):
        root = TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)

    def fixture(self, n, changes=None, **overrides):
        directory = self.root / str(len(list(self.root.iterdir())))
        directory.mkdir()
        meta = dict(revision='A', device='M4', os='test', power='ac', quality='high',
                    camera=47, map='Chama', enemy='Iron', density=1, seed=0, replay='a',
                    rss_bytes=2**20, warm_frames=1, sample_frames=100)
        meta.update(overrides)
        (directory / 'metadata.json').write_text(json.dumps(meta))
        with (directory / 'frames.csv').open('w', newline='') as f:
            writer = csv.DictWriter(f, COLUMNS)
            writer.writeheader()
            for i in range(101):
                row = dict.fromkeys(COLUMNS, 0)
                row.update(frame=i, warm=int(i == 0), focused=1, width=960, height=540,
                           fps=90, vsync='Fifo', aa='Msaa4', shadows='High', requested=n,
                           alive=n, engaged=n, visible=n, steps=1, render_seq=1+i//2,
                           render_us=1200, present_us=900, interval_us=16667)
                if n and i == 10:
                    row.update(hero_hits=1, enemy_hits=1, in_damage=1, out_damage=1)
                row.update((changes or {}).get(i, {}))
                writer.writerow(row)

    def report(self, code=0):
        result = subprocess.run([sys.executable, str(REPORT), str(self.root)],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result.stderr)
        return result.stdout + result.stderr

    def test_quantiles_render_duplicates_and_previous_interval(self):
        self.fixture(1, {0: dict(interval_us=66667), 1: dict(steps=4),
                         2: dict(interval_us=33333), 3: dict(steps=2, interval_us=33334),
                         4: dict(steps=2)}, screen_us=[17000, 19000])
        out = self.report()
        self.assertIn('[通过]', out)
        self.assertIn('应用=16.667/16.667/33.333ms >33.33ms=1 步差峰/末=0/+0', out)
        self.assertIn('渲染样本=50', out)
        self.assertIn('实际呈现=17.000/19.000/19.000ms', out)

    def test_unfocused_and_empty_failure(self):
        self.fixture(0, {0: dict(focused=0)})
        self.fixture(0, {i: dict(interval_us=33334) for i in range(1, 7)})
        self.fixture(2, {1: dict(engaged=1), 2: dict(alive=1), 3: dict(visible=1),
                         4: dict(steps=4), 5: dict(steps=0), 6: dict(steps=0), 7: dict(steps=0)})
        out = self.report()
        for text in ('失焦诊断=1', 'N=0 通过=0/1', 'P95=33334', 'P99=33334', '基线不可计算',
                     '固定步最大偏差=3', 'alive≠2', 'visible≠2', 'engaged≠2', '实际呈现=未采集'):
            self.assertIn(text, out)

    def test_repeat_boundaries_and_comparability(self):
        for rev, role, best in [('A', 'baseline', 1), ('B', 'candidate', 2)]:
            args = dict(revision=rev, role=role)
            for _ in range(3):
                self.fixture(0, **args)
                self.fixture(best, **args)
                self.fixture(best+1, {1: dict(engaged=best)}, **args)
        self.assertIn('容量倍率=2/1=2.000×', self.report())
        self.fixture(1, {1: dict(engaged=0)}, revision='A', role='baseline', seed=35)
        self.assertIn('容量倍率=2/1=2.000×', self.report())
        self.fixture(1, {1: dict(engaged=0)}, revision='A', role='baseline')
        self.assertNotIn('容量倍率=', self.report())

    def test_texture_does_not_count_even_with_focus(self):
        for _ in range(3):
            self.fixture(0, surface='texture')
            self.fixture(1, surface='texture')
            self.fixture(2, {1: dict(engaged=1)}, surface='texture')
        out = self.report()
        self.assertIn('离屏诊断=9', out)
        self.assertNotIn('前台应用容量=', out)

    def test_reject_partial_export(self):
        self.fixture(1, sample_frames=120)
        self.assertIn('incomplete', self.report(code=2))


if __name__ == '__main__':
    unittest.main()
