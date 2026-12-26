import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { summarize } from "./build-summary.mjs";

const dir = mkdtempSync(join(tmpdir(), "summary-"));
after(() => rmSync(dir, { recursive: true, force: true }));
const env = {
  GH_TOKEN: "fixture-token", GITHUB_REPOSITORY: "owner/game", GITHUB_RUN_ID: "45",
  GITHUB_RUN_ATTEMPT: "2", RUNNER_NAME: "mac-2", GITHUB_REF: "refs/tags/v0.6.0",
  CACHE_KEY: "release-123", MATCHED_KEY: "release-123", RESTORE_MS: "1250",
  BUILD_LOG: join(dir, "cargo.log"),
};
writeFileSync(env.BUILD_LOG, "\x1b[32m   Compiling\x1b[0m bevy v1\n   Compiling client v1\r\n Checking client v1\n Fresh other\n" +
  "    Finished `release` profile [optimized] target(s) in 1m 37s\r\n");
const step = name => ({ name, started_at: "2026-01-01T00:00:00Z", completed_at: "2026-01-01T00:01:13Z" });
const job = { runner_name: env.RUNNER_NAME, status: "in_progress", name: "macOS",
  steps: [step("Build macOS binary"), step("Sign, notarize and verify the macOS disk image")] };
const cache = { key: env.MATCHED_KEY, ref: "refs/heads/main", size_in_bytes: 2 ** 20 };
const response = data => ({ ok: true, json: async () => data });

test("identifies the active attempt and exact key across pages, filtering other tags and prefixes", async () => {
  const calls = [];
  const report = await summarize(env, async href => {
    const { pathname, searchParams } = new URL(href);
    calls.push(pathname);
    const first = searchParams.get("page") === "1";
    if (pathname.endsWith("/jobs")) {
      return response({ total_count: 2, jobs: [first ? { ...job, status: "completed" } : job] });
    }
    return response({ total_count: 3, actions_caches: first ?
      [{ ...cache, key: "release-1234" }, { ...cache, ref: "refs/tags/old" }] : [cache] });
  });
  assert.equal(calls.length, 4);
  assert.ok(calls.includes("/repos/owner/game/actions/runs/45/attempts/2/jobs"));
  for (const text of ["exact", "release-123", "1.0 MiB", "1.25 s", "refs/heads/main",
    "编译次数 | 2", "检查次数 | 1", "编译与测试 | 73 s", "签名与公证 | 73 s"]) {
    assert.ok(report.includes(text), text);
  }
});

test("reports fallback on the matched key and avoids ambiguous job or cache attribution", async () => {
  const report = await summarize({ ...env, CACHE_KEY: "release-other" }, async href =>
    response({ jobs: [job, job], actions_caches: [cache, cache] }));
  assert.match(report, /fallback/);
  assert.match(report, /来源键 .*release-123/);
  assert.doesNotMatch(report, /MiB|73 s/);
});

test("prefers the cache saved on the current tag even when the API prefixes refs/heads/", async () => {
  const legacy = { ...cache, ref: "refs/heads/" + env.GITHUB_REF, size_in_bytes: 3 * 2 ** 20 };
  const report = await summarize(env, async () => response({ jobs: [job], actions_caches: [cache, legacy] }));
  assert.match(report, /3\.0 MiB/);
  assert.ok(report.includes(legacy.ref));
});

test("miss skips cache lookup and reports available build and package timings", async () => {
  const calls = [];
  const steps = [step("Compile release client"), step("Package and verify both installers"),
    { ...step("Build Windows installer"), conclusion: "skipped" }];
  const report = await summarize({ ...env, MATCHED_KEY: "" }, async href => {
    calls.push(href);
    return response({ jobs: [{ ...job, steps }] });
  });
  assert.equal(calls.length, 1);
  assert.match(report, /miss/);
  assert.match(report, /预热或复验总耗时 \| 73 s/);
  assert.match(report, /Cargo 发布构建耗时 .*1m 37s/);
  assert.doesNotMatch(report, /编译与测试/);
  assert.match(report, /打包 \| 73 s/);
  assert.equal(report.match(/73 s/g).length, 2);
});

test("API failures do not obscure local results or expose tokens", async () => {
  const report = await summarize(env, async href => {
    if (href.includes("/jobs")) throw Error(env.GH_TOKEN);
    return { ok: false };
  });
  assert.match(report, /编译次数 \| 2/);
  assert.doesNotMatch(report, /fixture-token|MiB/);
});

test("CLI appends without credentials and exits successfully if output is unavailable", () => {
  const script = fileURLToPath(new URL("./build-summary.mjs", import.meta.url));
  const output = join(dir, "summary.md");
  writeFileSync(output, "existing\n");
  for (const path of [output, dir]) {
    execFileSync(process.execPath, [script], { stdio: "pipe", env: {
      ...process.env, GH_TOKEN: "", GITHUB_STEP_SUMMARY: path, BUILD_LOG: join(dir, "missing.log"),
    } });
  }
  assert.match(readFileSync(output, "utf8"), /^existing\n### 构建统计[\s\S]+未读取/);
});
