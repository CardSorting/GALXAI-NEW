// [LAYER: UI]
import type { Capability } from "@/types/galxai";

export type InspirationCategory = "Productivity" | "Analytics" | "Marketing";

export interface InspirationPrompt {
  id: string;
  label: string;
  category: InspirationCategory;
  summary: string;
  prompt: string;
  model: string;
  poolId?: string | null;
  capabilities: Capability[];
}

export const INSPIRATION_PROMPTS: InspirationPrompt[] = [
  {
    id: "kanban-board",
    label: "Kanban sprint board",
    category: "Productivity",
    summary: "Drag-free columns, quick task entry, and click-to-advance workflow",
    prompt:
      "Build a clean Kanban sprint board with Todo, In Progress, and Done columns, click-to-advance task cards, and an inline add-task form.",
    model: "claude-3-7-sonnet",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "ToolsAndCode"],
  },
  {
    id: "analytics-dashboard",
    label: "Inference analytics dashboard",
    category: "Analytics",
    summary: "Timeframe switcher, KPI cards, and hourly throughput chart",
    prompt:
      "Build an inference analytics dashboard with 24h/7d/30d timeframe switching, KPI cards, and an interactive hourly throughput bar chart.",
    model: "gpt-4o",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "Streaming"],
  },
  {
    id: "habit-tracker",
    label: "Daily focus & habit tracker",
    category: "Productivity",
    summary: "Completion ring, streak counters, and custom habit creation",
    prompt:
      "Create a calm daily habit tracker with completion percentage, streak counters, and an input to add new daily habits.",
    model: "gemini-2.5-pro",
    poolId: "pool_fast",
    capabilities: ["LowLatency", "Streaming"],
  },
  {
    id: "saas-landing",
    label: "SaaS landing & pricing page",
    category: "Marketing",
    summary: "Hero section with interactive Monthly/Annual pricing toggle",
    prompt:
      "Design a crisp SaaS landing page for a federated AI cloud with a hero section and an interactive Monthly/Annual pricing toggle.",
    model: "gpt-4o",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "ToolsAndCode"],
  },
];
