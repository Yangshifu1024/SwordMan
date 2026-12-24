#!/usr/bin/env bash
# Called only from the production environment. Never put secrets in build context.
set -euo pipefail
: "${CLOUDFLARE_ACCOUNT_ID:?missing account ID}" "${CLOUDFLARE_API_TOKEN:?missing API token}"
: "${DATABASE_URL:?missing PostgreSQL URI}" "${SWORDMAN_ORIGIN:?missing public HTTPS origin}"
secrets=$(mktemp --suffix=.json "$RUNNER_TEMP/swordman.XXXXXXXX")
trap 'rm -f "$secrets"' EXIT
node - "$secrets" <<'NODE'
const uri = process.env.DATABASE_URL;
let db, site;
try {
  db = new URL(uri);
  site = new URL(process.env.SWORDMAN_ORIGIN);
} catch { throw Error("Invalid production URL"); }
if (!["postgresql:", "postgres:"].includes(db.protocol) ||
    db.searchParams.getAll("sslmode").join() !== "verify-full") {
  throw Error("PostgreSQL must use sslmode=verify-full");
}
if (site.protocol !== "https:" || site.origin !== process.env.SWORDMAN_ORIGIN) {
  throw Error("SWORDMAN_ORIGIN must be an HTTPS origin without a trailing slash");
}
require("node:fs").writeFileSync(process.argv[2], JSON.stringify({ DATABASE_URL: uri }));
NODE
unset DATABASE_URL
deploy/cloudflare/node_modules/.bin/wrangler deploy --secrets-file "$secrets"
curl --retry 8 --retry-all-errors --retry-delay 6 --max-time 60 -fsS "$SWORDMAN_ORIGIN/healthz" | grep -qx ok
curl -fsS "$SWORDMAN_ORIGIN/api/mode" | jq -e '.persistent == true'
