import { appendFileSync, readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";
import { stripVTControlCharacters } from "node:util";

const phases = [
  ["编译与测试", /^(Build (Windows|Linux|macOS) binary|Check (Windows|macOS) binary|Lint and test client|Lint, test and build headless server)/],
  ["预热或复验总耗时", /^Compile release client$/],
  ["安装联机测试依赖", /^Install online test dependencies$/],
  ["联机验证", /^Test login, takeover/],
  ["打包", /^(Build Windows installer|Package and verify both installers|Build runtime image)/],
  ["DMG 制作、签名与公证", /^Sign, notarize and verify/],
];

const code = value => value ? "`" + value.replace(/[\r\n|`]/g, " ") + "`" : "—";
const time = ms => !Number.isFinite(ms) || ms < 0 ? "—" :
  ms < 1000 ? `${ms} ms` : `${Number((ms / 1000).toFixed(2))} s`;

function cacheSource(caches, env) {
  // The API's key filter also returns prefix matches. Ignore unrelated tag caches.
  const refs = [env.GITHUB_REF, env.GITHUB_REF?.startsWith("refs/tags/") && `refs/heads/${env.GITHUB_REF}`,
    env.GITHUB_BASE_REF && `refs/heads/${env.GITHUB_BASE_REF}`,
    `refs/heads/${env.DEFAULT_BRANCH || "main"}`];
  for (const ref of refs.filter(Boolean)) {
    const matches = caches.filter(c => c.key === env.MATCHED_KEY && c.ref === ref);
    if (matches.length) return matches.length === 1 ? matches[0] : undefined;
  }
}

export async function summarize(env = process.env, request = fetch) {
  const { CACHE_KEY: key, MATCHED_KEY: matched, GITHUB_RUN_ID: run, GITHUB_RUN_ATTEMPT: attempt } = env;
  const signal = AbortSignal.timeout(8000);
  async function list(path, field, params = {}) {
    if (!env.GH_TOKEN) return [];
    const url = new URL(`${env.GITHUB_API_URL || "https://api.github.com"}/repos/${env.GITHUB_REPOSITORY}/actions/${path}`);
    const all = [];
    for (let page = 1; ; page++) {
      url.search = new URLSearchParams({ ...params, per_page: 100, page });
      const response = await request(url.href, {
        signal, redirect: "error",
        headers: { Authorization: `Bearer ${env.GH_TOKEN}`, Accept: "application/vnd.github+json" },
      });
      if (!response.ok) return [];
      const { [field]: rows, total_count } = await response.json();
      all.push(...rows);
      if (!rows.length || all.length >= total_count || (total_count == null && rows.length < 100)) return all;
    }
  }

  const [jobs, caches] = await Promise.all([
    run && attempt ? list(`runs/${run}/attempts/${attempt}/jobs`, "jobs").catch(() => []) : [],
    matched ? list("caches", "actions_caches", { key: matched }).catch(() => []) : [],
  ]);
  // GITHUB_JOB is the YAML identifier, not the display name returned by the API.
  const active = jobs.filter(j => j.status === "in_progress" && env.RUNNER_NAME && j.runner_name === env.RUNNER_NAME);
  const job = active.length === 1 ? active[0] : undefined;
  const cache = cacheSource(caches, env);
  const status = !key ? "未记录" : !matched ? "miss" : matched === key ? "exact" : "fallback";
  const rows = [
    ["缓存命中", status], ["请求键", code(key)], ["来源键", code(matched)],
    ["缓存大小", Number.isFinite(cache?.size_in_bytes) ? `${(cache.size_in_bytes / 2 ** 20).toFixed(1)} MiB` : "—"],
    ["恢复耗时", time(Number(env.RESTORE_MS || NaN))],
  ];
  if (cache) rows.push(["来源分支或标签", code(cache.ref)]);
  try {
    const log = stripVTControlCharacters(readFileSync(env.BUILD_LOG, "utf8"));
    const count = pattern => log.match(pattern)?.length ?? 0;
    rows.push(["Cargo 编译次数", count(/^\s*Compiling\s+\S+/gm)], ["Cargo 检查次数", count(/^\s*Checking\s+\S+/gm)]);
    const durations = [...log.matchAll(/^\s*Finished `release` profile .* in (.+)$/gm)];
    if (durations.length) rows.push(["Cargo 发布构建耗时", code(durations.at(-1)[1])]);
  } catch {
    rows.push(["Cargo 日志", env.SKIPPED_BUILD === "true" ? "已命中，跳过编译" : "未读取"]);
  }
  for (const step of job?.steps ?? []) {
    const phase = phases.find(([, re]) => re.test(step.name));
    if (!phase || step.conclusion === "skipped") continue;
    rows.push([phase[0], time(Date.parse(step.completed_at) - Date.parse(step.started_at))]);
  }
  if (!job?.steps) rows.push(["步骤耗时", "无法确认当前任务或读取步骤"]);
  const title = code(job?.name || env.GITHUB_JOB || "Cargo");
  return `### 构建统计 · ${title}\n\n| 指标 | 结果 |\n| --- | --- |\n` +
    rows.map(([label, value]) => `| ${label} | ${value} |\n`).join("") + "\n";
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    appendFileSync(process.env.GITHUB_STEP_SUMMARY, await summarize());
  } catch {
    console.warn("无法写入构建统计，已跳过。");
  }
}
