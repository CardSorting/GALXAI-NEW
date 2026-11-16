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
