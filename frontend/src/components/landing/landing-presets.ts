// [LAYER: UI]
import { Hammer, Map as MapIcon, MessageCircle } from "lucide-react";
import type { InspirationCategory } from "@/data/inspiration-prompts";
import type { ChatMode } from "@/types/galxai";

export const SURPRISE_PROMPTS = [
  "Publish an editorial journal CMS on HEAV3NS-PRESS with essay pages and HEAV3NS-MICRO dark mode tokens.",
  "Create a product launch CMS with editable Home, Features, and Pricing pages in React + TypeScript.",
  "Build a developer docs and changelog CMS for HEAV3NS-PRESS with live search and HEAV3NS-MICRO updates.",
  "Launch a research notes & knowledge CMS with topic tags, Atom/RSS metadata, and custom React layouts.",
];

export const COMPOSER_MODES: {
  id: ChatMode;
  label: string;
  placeholder: string;
  cta: string;
  icon: typeof Hammer;
}[] = [
  {
    id: "build",
    label: "Build",
    placeholder:
      "Describe the CMS app to publish on HEAV3NS-PRESS (e.g. Editorial journal with React + TypeScript pages)…",
    cta: "Create CMS App",
    icon: Hammer,
  },
  {
    id: "plan",
    label: "Plan",
    placeholder:
      "Plan your CMS pages and HEAV3NS-MICRO overlays without altering the HEAV3NS-PRESS core…",
    cta: "Plan CMS",
    icon: MapIcon,
  },
  {
    id: "ask",
    label: "Ask",
    placeholder:
      "Ask about HEAV3NS-PRESS publishing, HEAV3NS-MICRO page updates, or React + TypeScript structure…",
    cta: "Ask Studio",
    icon: MessageCircle,
  },
];

export const QUICK_IDEAS = [
  "Editorial journal CMS on HEAV3NS-PRESS",
  "Developer docs & changelog CMS",
  "Product launch & pricing CMS",
  "Research notes & knowledge CMS",
] as const;

export const TEMPLATE_CATEGORIES: ("All" | InspirationCategory)[] = [
  "All",
  "Editorial",
  "Docs",
  "Brand",
  "Knowledge",
];

