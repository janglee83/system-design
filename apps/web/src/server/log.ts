import "server-only";

/**
 * Structured JSON logs (spec §9, A09). Keys that can carry secrets or personal text are masked at
 * any depth, so a careless field never leaks a token, a password or a learner's question.
 */

const SECRET_KEY = /cookie|authorization|password|token|secret|question|answer|api[-_]?key|history/i;

export function redact(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(redact);
  if (value && typeof value === "object") {
    return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, SECRET_KEY.test(k) ? "[redacted]" : redact(v)]));
  }
  return value;
}

export type Fields = Record<string, unknown>;
export interface Logger {
  info(code: string, fields?: Fields): void;
  warn(code: string, fields?: Fields): void;
  error(code: string, fields?: Fields): void;
}

export function createLogger(write: (line: string) => void = (l) => console.log(l), clock: () => string = () => new Date().toISOString()): Logger {
  const emit = (level: string, code: string, fields: Fields = {}) =>
    write(JSON.stringify({ at: clock(), level, code, ...(redact(fields) as Fields) }));
  return {
    info: (c, f) => emit("info", c, f),
    warn: (c, f) => emit("warn", c, f),
    error: (c, f) => emit("error", c, f),
  };
}

export const log = createLogger();
