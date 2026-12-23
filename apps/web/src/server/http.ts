import "server-only";
import type { z } from "@/lib/zod";
import type { Config } from "./config";
import type { Logger } from "./log";

/**
 * The one way to write an API route (plan Task 4). In order: feature gate, CSRF origin check and
 * JSON content type on state changes, body size limit measured on the stream, strict schema,
 * session, then the handler. Every response is `no-store` and carries a request id.
 */

export interface SessionUser {
  userId: string;
  handle: string;
  role: "member" | "admin";
}

export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    readonly extra: Record<string, unknown> = {},
  ) {
    super(code);
  }
}

export interface RouteDeps {
  config(): Config;
  session(req: Request): Promise<SessionUser | null>;
  log: Logger;
}

type Method = "GET" | "POST" | "PATCH" | "PUT" | "DELETE";
type Auth = "required" | "optional" | "none";
type UserFor<A extends Auth> = A extends "required" ? SessionUser : SessionUser | null;

export interface RouteOptions<S extends z.ZodType | undefined, A extends Auth> {
  method: Method;
  body?: S;
  /** Required with a body. */
  maxBytes?: number;
  auth: A;
  /** Which feature must be on; default "accounts". */
  feature?: "accounts" | "tutor" | "none";
}

export interface RouteContext<S extends z.ZodType | undefined, A extends Auth> {
  req: Request;
  body: S extends z.ZodType ? z.infer<S> : undefined;
  user: UserFor<A>;
  config: Config;
  requestId: string;
  log: Logger;
}

const STATE_CHANGING = new Set<Method>(["POST", "PATCH", "PUT", "DELETE"]);

export function errorResponse(status: number, code: string, extra: Record<string, unknown> = {}): Response {
  const headers: Record<string, string> = {};
  if (typeof extra.retryAfter === "number") headers["retry-after"] = String(Math.ceil(extra.retryAfter));
  return Response.json({ error: { code, ...extra } }, { status, headers });
}

async function readLimited(req: Request, max: number): Promise<string> {
  if (!req.body) return "";
  const reader = req.body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.byteLength;
    if (size > max) {
      await reader.cancel().catch(() => undefined);
      throw new ApiError(413, "request.too-large");
    }
    chunks.push(value);
  }
  const all = new Uint8Array(size);
  let o = 0;
  for (const c of chunks) {
    all.set(c, o);
    o += c.byteLength;
  }
  return new TextDecoder("utf-8", { fatal: true }).decode(all);
}

function withHeaders(res: Response, requestId: string): Response {
  // Response.redirect and some streams have immutable headers; copy into a fresh response then.
  try {
    res.headers.set("cache-control", "no-store");
    res.headers.set("x-request-id", requestId);
    return res;
  } catch {
    const copy = new Response(res.body, { status: res.status, statusText: res.statusText, headers: res.headers });
    copy.headers.set("cache-control", "no-store");
    copy.headers.set("x-request-id", requestId);
    return copy;
  }
}

export function makeRoute(depsOf: () => RouteDeps) {
  return function route<S extends z.ZodType | undefined = undefined, A extends Auth = Auth>(
    opts: RouteOptions<S, A>,
    handler: (ctx: RouteContext<S, A>) => Promise<unknown>,
  ): (req: Request) => Promise<Response> {
    return async (req: Request) => {
      const requestId = crypto.randomUUID();
      const started = Date.now();
      const deps = depsOf();
      let status = 500;
      let res: Response;
      try {
        const config = deps.config();
        const feature = opts.feature ?? "accounts";
        if ((feature === "accounts" && !config.features.accounts) || (feature === "tutor" && !config.features.tutor)) {
          throw new ApiError(404, "feature.off");
        }
        if (req.method !== opts.method) throw new ApiError(405, "request.method");
        if (STATE_CHANGING.has(opts.method)) {
          const origin = req.headers.get("origin");
          if (!origin || !config.publicOrigin || origin !== config.publicOrigin) throw new ApiError(403, "csrf.origin");
          const type = req.headers.get("content-type") ?? "";
          if (!/^application\/json(;|$)/i.test(type)) throw new ApiError(415, "request.content-type");
        }
        let body: unknown = undefined;
        if (opts.body) {
          const text = await readLimited(req, opts.maxBytes ?? 16_384);
          let raw: unknown;
          try {
            raw = JSON.parse(text);
          } catch {
            throw new ApiError(400, "request.invalid");
          }
          const parsed = opts.body.safeParse(raw);
          if (!parsed.success) throw new ApiError(400, "request.invalid");
          body = parsed.data;
        }
        const user = opts.auth === "none" ? null : await deps.session(req);
        if (opts.auth === "required" && !user) throw new ApiError(401, "auth.required");
        const out = await handler({ req, body: body as RouteContext<S, A>["body"], user: user as UserFor<A>, config, requestId, log: deps.log });
        res = out instanceof Response ? out : Response.json(out ?? {});
        status = res.status;
      } catch (e) {
        if (e instanceof ApiError) {
          status = e.status;
          res = errorResponse(e.status, e.code, e.extra);
        } else {
          status = 500;
          deps.log.error("server.error", { requestId, kind: e instanceof Error ? e.name : typeof e });
          res = errorResponse(500, "server.error");
        }
      }
      deps.log.info("request.done", { requestId, path: new URL(req.url).pathname, method: req.method, status, ms: Date.now() - started });
      return withHeaders(res, requestId);
    };
  };
}
