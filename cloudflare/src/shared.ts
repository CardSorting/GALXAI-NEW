// [LAYER: INFRASTRUCTURE]

export function isTerminalRunEvent(event: string): boolean {
  return event === "run.completed" || event === "run.failed" || event === "run.unknown";
}

export function safeJsonParse(raw: string): unknown {
  try {
    return JSON.parse(raw);
  } catch {
    return { raw };
  }
}

export function edgeErrorJson(
  status: number,
  code: string,
  message: string,
  extra?: Record<string, unknown>
): Response {
  return Response.json(
    {
      error: { code, message },
      ...(extra ?? {}),
    },
    { status }
  );
}

export function tryParseJsonObject(raw: string): Record<string, unknown> | null {
  try {
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === "object" && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}
