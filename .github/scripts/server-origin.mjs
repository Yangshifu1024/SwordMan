// Build one canonical HTTPS origin for native login, WSS and deployment probes.
import { appendFileSync } from "node:fs";

const host = process.env.SWORDMAN_SERVER_HOST ?? "";
const port = process.env.SWORDMAN_SERVER_PORT ?? "";
const label = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/i;
if (host.length > 253 || !host.includes(".") || !host.split(".").every(part => label.test(part))) {
  throw Error("Set SWORDMAN_SERVER_HOST to the public DNS name without a scheme, port or path");
}
if (!/^[1-9][0-9]{0,4}$/.test(port) || Number(port) > 65535) {
  throw Error("Set SWORDMAN_SERVER_PORT to a valid HTTPS port (usually 443)");
}
const url = new URL(`https://${host}:${port}`);
if (url.hostname !== host.toLowerCase()) throw Error("Invalid server hostname");
appendFileSync(process.env.GITHUB_OUTPUT, `origin=${url.origin}\n`);
