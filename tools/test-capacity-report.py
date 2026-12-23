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
           'surface_us,graph_us,present_us,full_ai,hit_stop,sim_us,tick,life,interval_us').split(',')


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
            tick = 0
            for i in range(101):
                row = dict.fromkeys(COLUMNS, 0)
                row.update(frame=i, warm=int(i == 0), focused=1, width=960, height=540,
                           fps=90, vsync='Fifo', aa='Msaa4', shadows='High', requested=n,
                           alive=n, engaged=n, visible=n, full_ai=n, life=100, steps=1,
                           render_seq=1+i//2,
                           render_us=1200, present_us=900, interval_us=16667)
                if n and i == 10:
                    row.update(hero_hits=1, enemy_hits=1, in_damage=1, out_damage=1)
                edits = (changes or {}).get(i, {})
                row.update(edits)
                tick += row['steps']
                row['tick'] = edits.get('tick', tick)
                writer.writerow(row)

    def report(self, code=0):
        result = subprocess.run([sys.executable, str(REPORT), str(self.root)],
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, code, result.stderr)
        return result.stdout + result.stderr

    @staticmethod
    def presentation(first=10000, tail=10000, gap=0, parts=100, unique=False):
        # Match the 100 x 16,667 us measurement in fixture().
        intervals = ([gap] if gap else []) + [(1666700 - first - tail - gap) / parts] * parts
        displayed = len(intervals) + 1
        metal = dict(displayed=displayed, first_offset_us=first, tail_us=tail, sample_s=1.6667)
        if unique:
            metal.update(coalesced=True, display_callbacks=displayed + 2,
                         duplicate_callbacks=2, coalesced_timestamps=1)
        return dict(screen_source='MTLDrawable.presentedTime', screen_us=intervals, metal=metal)

    def test_partial_displays_never_bias_screen_medians_or_change_application_results(self):
        self.fixture(1, **self.presentation())  # 16.467 ms, none over budget
        self.fixture(1, **self.presentation(first=1509209.333, parts=7))
        self.fixture(1, **self.presentation(tail=33333.001, parts=80))
        self.fixture(1, **self.presentation(gap=100000.001, parts=75))
        out = self.report()
        self.assertEqual(out.count('[通过][上屏覆盖不足]'), 3)
        self.assertIn('首部空缺=1509.209333ms', out)
        self.assertIn('尾部空缺=33.333001ms', out)
        self.assertIn('内部最大间隔=100.000001ms', out)
        self.assertEqual(out.count('实际呈现=覆盖不足'), 3)
        self.assertIn('N=1 上屏覆盖不足=3轮', out)
        self.assertIn('整段上屏帧率中位数=60.60 上屏P95≤16.667ms轮次=1/1', out)
        self.assertRegex(out, r'N=1 通过=4/4[^\n]*16\.467\s+0\.00%\s+1/4')

    def test_unique_display_rate_and_per_trial_threshold_at_layout_limit(self):
        for parts in (100, 100, 80):
            self.fixture(0)
            self.fixture(246, **self.presentation(parts=parts, unique=True))
        # The empty run must use matching instrumentation.
        for _ in range(3):
            self.fixture(0, **self.presentation(unique=True))
        out = self.report()
        self.assertIn('N=246 整段上屏帧率中位数=60.60 上屏P95≤16.667ms轮次=2/3', out)
        self.assertIn('已通过常规场地全部246个站位', out)
        self.assertNotIn('前台应用容量=', out)

    def test_equal_thresholds_allowed_but_missing_or_shortened_windows_are_unproven(self):
        self.fixture(0, **self.presentation(first=33333, tail=33333, gap=100000))
        for key in ('first_offset_us', 'tail_us', 'sample_s'):
            data = self.presentation()
            del data['metal'][key]
            self.fixture(0, **data)
        data = self.presentation(first=1509209.333, parts=7)
        data['metal']['first_offset_us'] = 0
        self.fixture(0, **data)
        data['metal']['sample_s'] -= 1.509209333
        self.fixture(0, **data)
        out = self.report()
        self.assertIn('N=0 通过=6/6', out)
        self.assertIn('N=0 上屏覆盖不足=5轮', out)
        self.assertEqual(out.count('缺少首尾边界或采样时长'), 3)
        self.assertIn('首尾及上屏间隔总和与采样时长不符', out)
        self.assertIn('上屏与应用采样时长不符', out)

    def test_invalid_display_bounds_and_coalesced_counts(self):
        for key, value in [('first_offset_us', -1), ('tail_us', float('nan')),
                           ('sample_s', 0), ('tail_us', True)]:
            data = self.presentation()
            data['metal'][key] = value
            self.fixture(0, **data)
        invalid = [
            dict(coalesced=1), dict(coalesced=False), dict(coalesced='false'),
            dict(display_callbacks=103.0), dict(display_callbacks=102),
            dict(display_callbacks=None), dict(duplicate_callbacks=2.0),
            dict(coalesced_timestamps=True), dict(coalesced_timestamps=0),
            dict(coalesced_timestamps=-1), dict(coalesced_timestamps=3),
            dict(coalesced_timestamps=102, duplicate_callbacks=102, display_callbacks=203),
        ]
        for change in invalid:
            data = self.presentation(unique=True)
            data['metal'].update(change)
            self.fixture(0, **data)
        out = self.report(code=2)
        self.assertEqual(out.count('invalid Metal display bounds'), 4)
        self.assertEqual(out.count('inconsistent coalesced Metal display counts'), len(invalid))

    def test_shared_drawables_cannot_be_complete_gpu_measurements(self):
        for complete, shared, conflicts in [(0, 1, 0), (0, 0, 1), (101, 0, 0), (0, 2, 0), (0, 0, 0)]:
            summary = dict(displayed=dict(count=101, complete=complete, coalesced=shared,
                                          clock_conflict=conflicts),
                           over_budget=dict(count=0, deadline=dict(both_in_time=0)))
            self.fixture(0, gpu=summary, **self.presentation(unique=True))
        out = self.report(code=2)
        self.assertEqual(out.count('[通过]'), 2)
        self.assertEqual(out.count('GPU summary differs'), 1)
        self.assertEqual(out.count('inconsistent GPU coalesced display counts'), 2)

    def test_display_policy_separates_variants_but_partial_coverage_keeps_app_boundary(self):
        def group(revision, role, unique):
            for i in range(3):
                for n in (0, 1, 2):
                    first = 50000 if revision == 'B' and i == 0 and n == 1 else 10000
                    self.fixture(n, {1: dict(engaged=1)} if n == 2 else None,
                                 revision=revision, role=role,
                                 **self.presentation(first=first, unique=unique))
        group('A', 'baseline', False)
        group('B', 'candidate', True)
        out = self.report()
        self.assertIn('display_times=strict', out)
        self.assertIn('display_times=unique', out)
        self.assertNotIn('容量倍率=', out)
        self.assertEqual(out.count('前台应用容量=1'), 2)
        self.assertRegex(out, r'N=1 通过=3/3[^\n]*0\.00%\s+2/3')
        group('C', 'baseline', True)
        out = self.report()
        self.assertEqual(out.count('容量倍率=1/1=1.000×'), 1)
        self.assertEqual(out.count('同条件 device='), 2)

    def test_quantiles_render_duplicates_and_previous_interval(self):
        self.fixture(1, {0: dict(interval_us=66667), 1: dict(steps=4),
                         2: dict(interval_us=33333), 3: dict(steps=2, interval_us=33334),
                         4: dict(steps=2)}, screen_us=[17000, 19000])
        out = self.report()
        self.assertIn('[通过]', out)
        self.assertIn('应用=16.667/16.667/33.333ms >33.33ms=1 步差峰/末=0/+0', out)
        self.assertIn('渲染样本=50', out)
        self.assertIn('实际呈现=17.000/19.000/19.000ms', out)
        self.assertIn('100.00%', out)

    def test_unknown_display_and_instrumentation_are_isolated(self):
        active = dict(hz=144, active=True, asleep=False)
        args = dict(display_hz=144, display_checks=[active, active])
        self.fixture(0, **args)
        self.fixture(0, pace='game', **args)
        self.fixture(0, pace='game', screen_source='MTLDrawable.presentedTime',
                     screen_us=[14000], metal=dict(displayed=2), **args)
        self.fixture(0, display_hz=144, display_checks=[active, dict(active, asleep=True)])
        out = self.report()
        self.assertIn('显示器休眠、切换或状态不明确', out)
        self.assertEqual(out.count('同条件 device='), 3)
        self.assertEqual(out.count('[通过]'), 3)

    def test_separate_gpu_callback_and_presentation_only_runs(self):
        screen = dict(screen_source='MTLDrawable.presentedTime', screen_us=[18000],
                      metal=dict(displayed=2))
        summary = dict(displayed=dict(count=2, complete=0),
                       over_budget=dict(count=1, deadline=dict(both_in_time=0)))
        self.fixture(0, **screen)
        self.fixture(0, gpu=summary, **screen)
        out = self.report()
        self.assertEqual(out.count('同条件 device='), 2)
        self.assertIn('GPU时间齐全=0/2 绘制跨度P95=—', out)
        self.fixture(0, gpu=summary, **dict(screen, screen_us=[10000]))
        self.assertIn('GPU summary differs', self.report(code=2))

    def test_reject_missing_metal_intervals_and_mislabelled_pacing(self):
        self.fixture(0, pace='game', flags=['--continuous'])
        self.fixture(0, screen_source='MTLDrawable.presentedTime',
                     screen_us=[14000], metal=dict(displayed=3))
        out = self.report(code=2)
        self.assertIn('continuous launch does not use game pacing', out)
        self.assertIn('incomplete Metal display intervals', out)

    def test_dense_stress_is_separate_and_cannot_raise_capacity(self):
        self.fixture(246, density='hex 1.56m')
        for n in [247, 926]:
            self.fixture(n, density='hex+midpoints 0.78m')
        out = self.report()
        self.assertEqual(out.count('[通过]'), 1)
        self.assertIn('加密站位诊断=2', out)
        for n in [246, 927]:
            self.fixture(n, density='hex+midpoints 0.78m')
        self.fixture(247, density='hex 1.56m')
        self.assertEqual(self.report(code=2).count('count incompatible'), 3)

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

    def test_scripted_replay_default_and_special_window_modes(self):
        # --continuous is part of the ordinary harness, including old metadata.
        self.fixture(1, flags=['--continuous', '--mute-output', '--capacity=1'])
        for flag in ('--capacity-unpaced', '--capacity-no-vsync'):
            self.fixture(1, flags=['--continuous', flag])
        self.fixture(1, flags=['--capacity-texture'])
        self.fixture(1, flags=['--capacity-texture', '--capacity-sync'],
                     surface='texture', pace='gpu-sync')
        out = self.report()
        self.assertIn('mode=scripted-replay', out)
        self.assertIn('pace=gpu-sync', out)
        self.assertEqual(out.count('[通过]'), 1)
        self.assertEqual(out.count('[诊断]'), 4)
        self.assertEqual(out.count('专项窗口诊断=1'), 2)
        self.assertEqual(out.count('离屏诊断=1'), 2)

    def test_special_flags_cannot_supply_a_foreground_boundary(self):
        for _ in range(3):
            for n in (0, 1, 2):
                self.fixture(n, {1: dict(engaged=1)} if n == 2 else None,
                             flags=['--capacity-no-vsync'])
        out = self.report()
        self.assertIn('专项窗口诊断=9', out)
        self.assertNotIn('前台应用容量=', out)

    def test_straddling_warmup_keeps_all_ticks_without_requiring_identical_hit_counts(self):
        self.fixture(1, {0: dict(steps=2), 7: dict(hero_hits=1, out_damage=2)},
                     warm_ticks=1, sample_ticks=101)
        self.fixture(1, {1: dict(steps=2)}, warm_ticks=1, sample_ticks=101)
        out = self.report()
        self.assertEqual(out.count('[通过]'), 2)
        self.assertIn('N=1 通过=2/2', out)
        self.fixture(1, warm_ticks=1, sample_ticks=101)
        self.assertIn('fixed-step window differs', self.report(code=2))

    def test_reject_inconsistent_counters_and_wrong_trace(self):
        self.fixture(1, {4: dict(tick=3)})
        self.fixture(1, {4: dict(hit_stop=2)})
        self.fixture(1, {4: dict(full_ai=2)})
        self.fixture(1, {4: dict(render_seq=1)})
        self.fixture(1, flags=['--capacity=2'])
        self.fixture(1, warm_ticks=2, sample_ticks=99)
        self.fixture(1, flags=['--capacity-sync'])
        out = self.report(code=2)
        for error in ('tick does not match steps', 'hit_stop exceeds steps',
                      'full_ai exceeds requested', 'render_seq went backwards',
                      'requested count differs', 'warmup marker differs',
                      'gpu-sync requires a texture'):
            self.assertIn(error, out)

    def test_combat_and_render_progress_gate(self):
        self.fixture(2, {1: dict(hit_stop=1, full_ai=0), 2: dict(steps=0, full_ai=0)})
        self.fixture(2, {3: dict(steps=2, hit_stop=1, full_ai=1)})
        self.fixture(2, {4: dict(life=0)})
        self.fixture(2, {i: dict(hit_stop=1) for i in range(1, 101)})
        self.fixture(2, {i: dict(render_seq=1) for i in range(1, 101)})
        self.fixture(2, {i: dict(render_us=0) for i in range(1, 101)})
        out = self.report()
        self.assertEqual(out.count('[通过]'), 1)
        self.assertIn('停顿步=1 推进帧最少full_ai=2', out)
        self.assertIn('full_ai≠2', out)
        self.assertIn('角色气血归零', out)
        self.assertIn('没有推进战斗的固定步', out)
        self.assertEqual(out.count('未观察到有效渲染进度'), 2)

    def test_reject_partial_export(self):
        self.fixture(1, sample_frames=120)
        self.assertIn('incomplete', self.report(code=2))


if __name__ == '__main__':
    unittest.main()
