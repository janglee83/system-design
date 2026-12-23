import "server-only";

/**
 * The only hosts the server may call (spec §9, A10), and only when the feature is configured.
 * Browser navigations to the providers' consent pages are links, not server requests, but those
 * hosts are listed too so the redirect URLs built here pass the same check.
 */
export const ALLOWED_HOSTS: readonly string[] = [
  "api.anthropic.com",
  // Google sign-in: consent page, token endpoint.
  "accounts.google.com",
  "oauth2.googleapis.com",
  // GitHub sign-in: consent page and token endpoint, user API.
  "github.com",
  "api.github.com",
];

export function assertAllowed(url: string): void {
  const u = new URL(url);
  if (u.protocol !== "https:" || !ALLOWED_HOSTS.includes(u.hostname)) throw new Error(`egress.blocked: ${u.hostname}`);
}
