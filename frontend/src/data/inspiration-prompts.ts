// [LAYER: UI]
import type { Capability } from "@/types/galxai";

export type InspirationCategory = "Editorial" | "Docs" | "Brand" | "Knowledge";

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
    id: "editorial-journal",
    label: "Editorial journal & essay CMS",
    category: "Editorial",
    summary:
      "HEAV3NS-PRESS CAS/WAL publishing core with HEAV3NS-MICRO live page edits and a React + TypeScript reader client",
    prompt:
      "Publish an editorial journal CMS on HEAV3NS-PRESS with long-form essay pages, category filtering, and HEAV3NS-MICRO theme customization in React + TypeScript.",
    model: "claude-3-7-sonnet",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "ToolsAndCode"],
  },
  {
    id: "docs-portal",
    label: "Developer docs & changelog CMS",
    category: "Docs",
    summary:
      "Versioned documentation pages, instant search, and HEAV3NS-MICRO page updates without touching HEAV3NS-PRESS core",
    prompt:
      "Build a developer docs and changelog CMS for HEAV3NS-PRESS with sidebar page navigation, live search, and HEAV3NS-MICRO release page updates.",
    model: "gpt-4o",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "Streaming"],
  },
  {
    id: "brand-cms",
    label: "Product launch & marketing CMS",
    category: "Brand",
    summary:
      "Multi-page product story, pricing & FAQ sections managed by HEAV3NS-MICRO over an immutable HEAV3NS-PRESS runtime",
    prompt:
      "Create a product launch CMS on HEAV3NS-PRESS with editable Home, Features, and Pricing pages customized through HEAV3NS-MICRO in React + TypeScript.",
    model: "gpt-4o",
    poolId: "pool_reasoning",
    capabilities: ["Reasoning", "ToolsAndCode"],
  },
  {
    id: "digital-garden",
    label: "Research notes & knowledge CMS",
    category: "Knowledge",
    summary:
      "Tagged research notes, Atom/RSS syndication metadata, and HEAV3NS-MICRO layout overlays in React + TypeScript",
    prompt:
      "Launch a research notes and knowledge base CMS on HEAV3NS-PRESS with topic tags, reading time, and HEAV3NS-MICRO page customization.",
    model: "gemini-2.5-pro",
    poolId: "pool_fast",
    capabilities: ["LowLatency", "Streaming"],
  },
];
