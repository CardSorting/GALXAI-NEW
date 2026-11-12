// [LAYER: UI]
export interface ModelOption {
  id: string;
  label: string;
  provider: string;
  badge: string;
}

export const MODELS: ModelOption[] = [
  {
    id: "claude-3-7-sonnet",
    label: "claude-3-7-sonnet",
    provider: "Anthropic",
    badge: "Reasoning",
  },
  {
    id: "gpt-4o",
    label: "gpt-4o",
    provider: "OpenAI",
    badge: "Balanced",
  },
  {
    id: "gemini-2.5-pro",
    label: "gemini-2.5-pro",
    provider: "Gemini",
    badge: "Long Context",
  },
  {
    id: "o3-mini",
    label: "o3-mini",
    provider: "OpenAI",
    badge: "Fast",
  },
];

