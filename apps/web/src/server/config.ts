import "server-only";
import type { TutorLimits } from "@/contracts";

/**
 * Server configuration (spec §10). Validated once; a missing required value fails fast, and an
 * optional feature whose values are absent is simply off. Secrets are reachable only through
 * functions, so a logged or serialized config never contains them.
 */

export class ConfigError extends Error {}

/** Owner decision A3. Environment values may lower or raise these at deploy time. */
export const TUTOR_LIMITS = {
  model: "claude-sonnet-5-5",
  monthlyCapUsd: 50,
  perUserHourly: 20,
  perUserDaily: 100,
  signedInOnly: true,
  maxQuestionChars: 2000,
  maxHistoryTurns: 10,
  maxDesignNodes: 100,
} as const satisfies TutorLimits;

export interface Features {
  accounts: boolean;
  google: boolean;
  github: boolean;
  local: boolean;
  tutor: boolean;
  testAuth: boolean;
  fakeTutor: boolean;
}

export interface OAuthClient {
  clientId: string;
  clientSecret(): string;
}

export interface Config {
  production: boolean;
  /** Exact origin, e.g. https://lab.example.org; null when accounts are off. */
  publicOrigin: string | null;
  features: Features;
  databaseUrl(): string;
  cookieSecret(): string;
  google: OAuthClient | null;
  github: OAuthClient | null;
  inviteCodeHashes: string[];
  tutor: {
    provider: "anthropic" | "fake" | null;
    apiKey(): string;
    model: string;
    monthlyCapUsd: number;
    perUserHourly: number;
    perUserDaily: number;
  };
}

type Env = Record<string, string | undefined>;
const val = (env: Env, k: string): string => (env[k] ?? "").trim();
const secret = (v: string) => () => v;

function positive(env: Env, key: string, fallback: number): number {
  const raw = val(env, key);
  if (!raw) return fallback;
  const n = Number(raw);
  if (!Number.isFinite(n) || n <= 0) throw new ConfigError(`${key} must be a positive number`);
  return n;
}

function origin(raw: string): string {
  let u: URL;
  try {
    u = new URL(raw);
  } catch {
    throw new ConfigError("SD_PUBLIC_ORIGIN must be an absolute URL");
  }
  if (u.origin !== raw.replace(/\/$/, "") || (u.protocol !== "https:" && u.protocol !== "http:")) {
    throw new ConfigError("SD_PUBLIC_ORIGIN must be an origin only (scheme, host, optional port), with no path");
  }
  return u.origin;
}

export function loadConfig(env: Env): Config {
  const production = val(env, "NODE_ENV") === "production";
  if (production && val(env, "SD_AUTH_TEST_PROVIDER")) throw new ConfigError("SD_AUTH_TEST_PROVIDER is a test switch and is refused in production");
  if (production && val(env, "SD_TUTOR_PROVIDER")) throw new ConfigError("SD_TUTOR_PROVIDER is a test switch and is refused in production");

  const databaseUrl = val(env, "DATABASE_URL");
  const accounts = databaseUrl !== "";
  let publicOrigin: string | null = null;
  let cookieSecret = "";
  if (accounts) {
    const o = val(env, "SD_PUBLIC_ORIGIN");
    if (!o) throw new ConfigError("SD_PUBLIC_ORIGIN is required with DATABASE_URL");
    publicOrigin = origin(o);
    cookieSecret = val(env, "SD_COOKIE_SECRET");
    if (cookieSecret.length < 32) throw new ConfigError("SD_COOKIE_SECRET must be at least 32 characters");
  }

  const oauth = (prefix: string): OAuthClient | null => {
    const id = val(env, `${prefix}_CLIENT_ID`);
    const sec = val(env, `${prefix}_CLIENT_SECRET`);
    return accounts && id && sec ? { clientId: id, clientSecret: secret(sec) } : null;
  };
  const google = oauth("SD_GOOGLE");
  const github = oauth("SD_GITHUB");

  const fakeTutor = val(env, "SD_TUTOR_PROVIDER") === "fake";
  if (val(env, "SD_TUTOR_PROVIDER") && !fakeTutor) throw new ConfigError("SD_TUTOR_PROVIDER accepts only 'fake'");
  const apiKey = val(env, "ANTHROPIC_API_KEY");
  const provider = !accounts ? null : fakeTutor ? "fake" : apiKey ? "anthropic" : null;

  const inviteCodeHashes = val(env, "SD_INVITE_CODES")
    .split(",")
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
  if (inviteCodeHashes.some((h) => !/^[0-9a-f]{64}$/.test(h))) throw new ConfigError("SD_INVITE_CODES must be SHA-256 hex hashes");

  return {
    production,
    publicOrigin,
    features: {
      accounts,
      google: google !== null,
      github: github !== null,
      local: accounts && val(env, "SD_LOCAL_ACCOUNTS") === "1",
      tutor: provider !== null,
      testAuth: accounts && val(env, "SD_AUTH_TEST_PROVIDER") === "1",
      fakeTutor: provider === "fake",
    },
    databaseUrl: secret(databaseUrl),
    cookieSecret: secret(cookieSecret),
    google,
    github,
    inviteCodeHashes,
    tutor: {
      provider,
      apiKey: secret(apiKey),
      model: val(env, "SD_TUTOR_MODEL") || TUTOR_LIMITS.model,
      monthlyCapUsd: positive(env, "SD_TUTOR_MONTHLY_CAP_USD", TUTOR_LIMITS.monthlyCapUsd),
      perUserHourly: positive(env, "SD_TUTOR_USER_HOURLY", TUTOR_LIMITS.perUserHourly),
      perUserDaily: positive(env, "SD_TUTOR_USER_DAILY", TUTOR_LIMITS.perUserDaily),
    },
  };
}

let cached: Config | null = null;
/** The process configuration, loaded on first use. */
export function getConfig(): Config {
  cached ??= loadConfig(process.env);
  return cached;
}
