import { DurableObject } from "cloudflare:workers";

const idleMs = 30 * 60 * 1000;

export class GameServer extends DurableObject {
  constructor(ctx, env) {
    super(ctx, env);
    if (!env.DATABASE_URL) throw new Error("Missing database binding");
    this.container = ctx.container;
    this.ready = null;
    // A running instance can outlive its Worker. Replace it on version
    // changes so tags deploy the matching server and any rotated secrets.
    ctx.blockConcurrencyWhile(async () => {
      if (!this.container.running) return;
      const info = await this.container.inspect();
      if (info?.labels.version !== env.VERSION.id) {
        await this.container.destroy();
      } else {
        await this.container.setInactivityTimeout(idleMs);
      }
    });
  }

  async start() {
    const container = this.container;
    if (!container.running) {
      container.start({
        image: container.images.server,
        instance: "basic",
        labels: { version: this.env.VERSION.id },
        env: { DATABASE_URL: this.env.DATABASE_URL },
        enableInternet: true,
      });
      await container.setInactivityTimeout(idleMs);
    }
    // Probe only health while the server migrates. Never replay a player POST.
    const until = Date.now() + 45000;
    while (container.running && Date.now() < until) {
      try {
        const check = await container.getTcpPort(8080).fetch("http://container/healthz");
        if (check.ok && await check.text() === "ok") return;
      } catch {
        // The port takes time to open on cold start.
      }
      await new Promise(resolve => setTimeout(resolve, 500));
    }
    throw new Error("Game server did not become ready");
  }

  async fetch(request) {
    try {
      if (!this.container.running) this.ready = null;
      this.ready ??= this.start();
      await this.ready;
      const url = new URL(request.url);
      return await this.container.getTcpPort(8080).fetch(
        new Request("http://container" + url.pathname + url.search, request)
      );
    } catch {
      this.ready = null;
      return Response.json({error:"游戏服务正在启动，请重试"}, {status:503});
    }
  }
}

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const path = url.pathname;
    if (path === "/") {
      url.pathname = "/index.html";
      return env.ASSETS.fetch(new Request(url, request));
    }
    if (!path.startsWith("/api/") && !["/admin", "/healthz", "/ws"].includes(path)) {
      return env.ASSETS.fetch(request);
    }
    // Validate against the public origin before forwarding through the
    // private container hop, where the Host header may be rewritten.
    const origin = request.headers.get("Origin");
    if (origin && origin !== url.origin) return new Response(null, {status: 403});
    const forwarded = new Request(request);
    forwarded.headers.delete("Origin");
    return env.GAME.getByName("qingmo-1").fetch(forwarded);
  },
};
