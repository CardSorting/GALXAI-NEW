// [LAYER: UI]
import type { AppSettings } from "@/types/galxai";

export type InferenceTierKind = "free" | "standard" | "pro" | "enterprise";

export interface PlatformSignupRequest {
  email: string;
  display_name: string;
  password: string;
  workspace_name?: string;
  plan_tier?: InferenceTierKind;
}

export interface PlatformLoginRequest {
  email: string;
  password: string;
  tenant_id?: string;
}

export interface PlatformAuthSessionResponse {
  account_id: string;
  email: string;
  display_name: string;
  tenant_id: string;
  tenant_name: string;
  tenant_slug: string;
  plan_tier: InferenceTierKind;
  role_id: string;
  permissions: string[];
  token_id: string;
  bearer_token: string;
  expires_at: string | null;
}

export interface PlatformAuthPrincipal {
  tenant_id: string;
  account_id: string | null;
  email?: string | null;
  display_name?: string | null;
  role_id: string;
  permissions: string[];
  plan_tier?: InferenceTierKind;
  token_id?: string | null;
}

export interface PlatformRoleInfo {
  role_id: string;
  description: string;
  permissions: string[];
}

export interface CreateScopedTokenRequest {
  label: string;
  role_id: string;
  scopes_override?: string[];
  expires_in_hours?: number;
}

export interface IssuedScopedTokenResponse {
  token_id: string;
  tenant_id: string;
  account_id: string | null;
  role_id: string;
  label: string;
  permissions: string[];
  bearer_token: string;
  expires_at: string | null;
  created_at: string;
}

export interface ScopedTokenSummary {
  token_id: string;
  tenant_id: string;
  account_id: string | null;
  role_id: string;
  label: string;
  permissions: string[];
  expires_at: string | null;
  revoked_at: string | null;
  created_at: string;
}

export interface PlatformAuditRecord {
  event_id: string;
  tenant_id: string;
  actor_account_id: string | null;
  actor_role_id: string;
  action: string;
  target_type: string;
  target_id: string | null;
  outcome: string;
  reason: string | null;
  created_at: string;
}

function buildUrl(settings: Pick<AppSettings, "apiBaseUrl">, path: string): string {
  const base = settings.apiBaseUrl.trim().replace(/\/$/, "");
  return base ? `${base}${path}` : path;
}

async function authRequest<T>(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
  path: string,
  init: RequestInit = {},
  requireAuth = true,
): Promise<T> {
  const headers: Record<string, string> = {
    "Content-Type": "application/json",
    ...(init.headers as Record<string, string> | undefined),
  };
  if (requireAuth && settings.bearerToken.trim()) {
    headers.Authorization = `Bearer ${settings.bearerToken.trim()}`;
  }
  const res = await fetch(buildUrl(settings, path), {
    ...init,
    headers,
    signal: AbortSignal.timeout(6000),
  });
  const text = await res.text();
  let parsed: unknown = null;
  try {
    parsed = text ? JSON.parse(text) : null;
  } catch {
    parsed = text;
  }
  if (!res.ok) {
    const errMsg =
      (parsed as { error?: { message?: string } } | null)?.error?.message ??
      (typeof parsed === "string" && parsed ? parsed : `Request failed (${res.status})`);
    const err = new Error(errMsg) as Error & { status?: number };
    err.status = res.status;
    throw err;
  }
  return parsed as T;
}

export function signupPlatformAccount(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
  req: PlatformSignupRequest,
): Promise<PlatformAuthSessionResponse> {
  return authRequest<PlatformAuthSessionResponse>(
    settings,
    "/v1/auth/signup",
    { method: "POST", body: JSON.stringify(req) },
    false,
  );
}

export function loginPlatformAccount(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
  req: PlatformLoginRequest,
): Promise<PlatformAuthSessionResponse> {
  return authRequest<PlatformAuthSessionResponse>(
    settings,
    "/v1/auth/login",
    { method: "POST", body: JSON.stringify(req) },
    false,
  );
}

export async function logoutPlatformAccount(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
): Promise<void> {
  await fetch(buildUrl(settings, "/v1/auth/logout"), {
    method: "POST",
    headers: { Authorization: `Bearer ${settings.bearerToken.trim()}` },
    signal: AbortSignal.timeout(4000),
  });
}

export function getPlatformMe(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
): Promise<PlatformAuthPrincipal> {
  return authRequest<PlatformAuthPrincipal>(settings, "/v1/auth/me");
}

export function listPlatformRoles(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
): Promise<PlatformRoleInfo[]> {
  return authRequest<PlatformRoleInfo[]>(settings, "/v1/auth/roles");
}

export function listScopedTokens(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
): Promise<ScopedTokenSummary[]> {
  return authRequest<ScopedTokenSummary[]>(settings, "/v1/auth/tokens");
}

export function createScopedToken(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
  req: CreateScopedTokenRequest,
): Promise<IssuedScopedTokenResponse> {
  return authRequest<IssuedScopedTokenResponse>(settings, "/v1/auth/tokens", {
    method: "POST",
    body: JSON.stringify(req),
  });
}

export function revokeScopedToken(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
  tokenId: string,
): Promise<{ status: string; token_id: string }> {
  return authRequest<{ status: string; token_id: string }>(
    settings,
    "/v1/auth/tokens/revoke",
    { method: "POST", body: JSON.stringify({ token_id: tokenId }) },
  );
}

export function listAuthAudit(
  settings: Pick<AppSettings, "apiBaseUrl" | "bearerToken">,
): Promise<PlatformAuditRecord[]> {
  return authRequest<PlatformAuditRecord[]>(settings, "/v1/auth/audit");
}
