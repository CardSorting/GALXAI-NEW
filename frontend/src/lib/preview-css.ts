// [LAYER: UI]

/**
 * Self-contained Preflight + Tailwind-compatible utility CSS for sandboxed
 * preview iframes so CMS apps render deterministically completely offline.
 */
export const PREVIEW_OFFLINE_CSS = `
@layer base {
  *, *::before, *::after {
    box-sizing: border-box;
    border: 0 solid var(--cms-border, #e2e8f0);
  }
  body {
    margin: 0;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    line-height: 1.5;
  }
  h1, h2, h3, h4, h5, h6, p {
    margin: 0;
  }
  button, input, textarea, select {
    font: inherit;
    color: inherit;
    margin: 0;
  }
  button {
    background: transparent;
    padding: 0;
    cursor: pointer;
  }
}

@layer utilities {
  .min-h-screen { min-height: 100vh; }
  .sticky { position: sticky; }
  .relative { position: relative; }
  .absolute { position: absolute; }
  .top-0 { top: 0; }
  .top-full { top: 100%; }
  .right-0 { right: 0; }
  .left-0 { left: 0; }
  .z-10 { z-index: 10; }
  .z-20 { z-index: 20; }
  .z-30 { z-index: 30; }
  .block { display: block; }
  .inline-block { display: inline-block; }
  .flex { display: flex; }
  .inline-flex { display: inline-flex; }
  .grid { display: grid; }
  .hidden { display: none; }
  .overflow-hidden { overflow: hidden; }
  .overflow-y-auto { overflow-y: auto; }
  .whitespace-nowrap { white-space: nowrap; }
  .truncate { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

  .flex-col { flex-direction: column; }
  .flex-row { flex-direction: row; }
  .flex-wrap { flex-wrap: wrap; }
  .flex-1 { flex: 1 1 0%; }
  .shrink-0 { flex-shrink: 0; }
  .items-start { align-items: flex-start; }
  .items-center { align-items: center; }
  .justify-center { justify-content: center; }
  .justify-between { justify-content: space-between; }

  .grid-cols-1 { grid-template-columns: repeat(1, minmax(0, 1fr)); }
  .grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }

  .w-8 { width: 2rem; }
  .h-8 { height: 2rem; }
  .w-40 { width: 10rem; }
  .w-48 { width: 12rem; }
  .w-56 { width: 14rem; }
  .w-64 { width: 16rem; }
  .max-w-\\[140px\\] { max-width: 140px; }
  .w-full { width: 100%; }
  .min-w-0 { min-width: 0; }
  .max-h-72 { max-height: 18rem; }
  .max-w-xs { max-width: 20rem; }
  .max-w-3xl { max-width: 48rem; }
  .max-w-4xl { max-width: 56rem; }
  .max-w-6xl { max-width: 72rem; }

  .mx-auto { margin-left: auto; margin-right: auto; }
  .ml-auto { margin-left: auto; }
  .mt-auto { margin-top: auto; }
  .mb-2 { margin-bottom: 0.5rem; }
  .mb-3 { margin-bottom: 0.75rem; }
  .mt-0\\.5 { margin-top: 0.125rem; }
  .mt-1 { margin-top: 0.25rem; }
  .mt-1\\.5 { margin-top: 0.375rem; }
  .mt-2 { margin-top: 0.5rem; }
  .mt-2\\.5 { margin-top: 0.625rem; }
  .mt-3 { margin-top: 0.75rem; }
  .mt-4 { margin-top: 1rem; }
  .mt-6 { margin-top: 1.5rem; }
  .mt-8 { margin-top: 2rem; }

  .gap-1 { gap: 0.25rem; }
  .gap-1\\.5 { gap: 0.375rem; }
  .gap-2 { gap: 0.5rem; }
  .gap-3 { gap: 0.75rem; }
  .gap-4 { gap: 1rem; }
  .gap-6 { gap: 1.5rem; }

  .space-y-1 > :not(:first-child) { margin-top: 0.25rem; }
  .space-y-1\\.5 > :not(:first-child) { margin-top: 0.375rem; }
  .space-y-2 > :not(:first-child) { margin-top: 0.5rem; }
  .space-y-3 > :not(:first-child) { margin-top: 0.75rem; }
  .space-y-4 > :not(:first-child) { margin-top: 1rem; }

  .p-1\\.5 { padding: 0.375rem; }
  .p-2 { padding: 0.5rem; }
  .p-3 { padding: 0.75rem; }
  .p-3\\.5 { padding: 0.875rem; }
  .p-4 { padding: 1rem; }
  .p-5 { padding: 1.25rem; }
  .p-6 { padding: 1.5rem; }
  .p-8 { padding: 2rem; }
  .px-2 { padding-left: 0.5rem; padding-right: 0.5rem; }
  .px-2\\.5 { padding-left: 0.625rem; padding-right: 0.625rem; }
  .px-3 { padding-left: 0.75rem; padding-right: 0.75rem; }
  .px-4 { padding-left: 1rem; padding-right: 1rem; }
  .px-5 { padding-left: 1.25rem; padding-right: 1.25rem; }
  .px-6 { padding-left: 1.5rem; padding-right: 1.5rem; }
  .py-0\\.5 { padding-top: 0.125rem; padding-bottom: 0.125rem; }
  .py-1 { padding-top: 0.25rem; padding-bottom: 0.25rem; }
  .py-1\\.5 { padding-top: 0.375rem; padding-bottom: 0.375rem; }
  .py-2 { padding-top: 0.5rem; padding-bottom: 0.5rem; }
  .py-3 { padding-top: 0.75rem; padding-bottom: 0.75rem; }
  .py-3\\.5 { padding-top: 0.875rem; padding-bottom: 0.875rem; }
  .py-4 { padding-top: 1rem; padding-bottom: 1rem; }
  .py-6 { padding-top: 1.5rem; padding-bottom: 1.5rem; }
  .py-8 { padding-top: 2rem; padding-bottom: 2rem; }
  .gap-8 { gap: 2rem; }
  .pb-4 { padding-bottom: 1rem; }
  .pt-2 { padding-top: 0.5rem; }
  .pt-2\\.5 { padding-top: 0.625rem; }
  .pt-3 { padding-top: 0.75rem; }
  .pt-5 { padding-top: 1.25rem; }
  .pt-6 { padding-top: 1.5rem; }

  .border { border-width: 1px; border-style: solid; }
  .border-2 { border-width: 2px; border-style: solid; }
  .border-t { border-top-width: 1px; border-top-style: solid; }
  .border-b { border-bottom-width: 1px; border-bottom-style: solid; }
  .border-current\\/10 { border-color: rgba(148, 163, 184, 0.22); border-color: color-mix(in srgb, currentColor 12%, transparent); }
  .rounded-none { border-radius: 0px; }
  .rounded-md { border-radius: 0.375rem; }
  .rounded-lg { border-radius: 0.5rem; }
  .rounded-xl { border-radius: 0.75rem; }
  .rounded-full { border-radius: 9999px; }
  .text-right { text-align: right; }
  .opacity-70 { opacity: 0.7; }

  .font-sans { font-family: var(--cms-font, ui-sans-serif, system-ui, sans-serif); }
  .font-mono { font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace; }
  .font-medium { font-weight: 500; }
  .font-semibold { font-weight: 600; }
  .font-bold { font-weight: 700; }
  .text-\\[10px\\] { font-size: 10px; line-height: 1.4; }
  .text-\\[11px\\] { font-size: 11px; line-height: 1.4; }
  .text-xs { font-size: 0.75rem; line-height: 1rem; }
  .text-sm { font-size: 0.875rem; line-height: 1.25rem; }
  .text-base { font-size: 1rem; line-height: 1.5rem; }
  .text-lg { font-size: 1.125rem; line-height: 1.75rem; }
  .text-xl { font-size: 1.25rem; line-height: 1.75rem; }
  .text-2xl { font-size: 1.5rem; line-height: 2rem; }
  .text-3xl { font-size: 1.875rem; line-height: 2.25rem; }
  .text-4xl { font-size: 2.25rem; line-height: 2.5rem; }
  .text-left { text-align: left; }
  .text-center { text-align: center; }
  .uppercase { text-transform: uppercase; }
  .tracking-tight { letter-spacing: -0.025em; }
  .tracking-wider { letter-spacing: 0.05em; }
  .leading-7 { line-height: 1.75rem; }
  .leading-relaxed { line-height: 1.625; }
  .antialiased { -webkit-font-smoothing: antialiased; -moz-osx-font-smoothing: grayscale; }
  .line-clamp-2 {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .bg-slate-50 { background-color: #f8fafc; }
  .text-slate-900 { color: #0f172a; }
  .bg-white { background-color: #ffffff; }
  .text-white { color: #ffffff; }
  .bg-slate-900 { background-color: #0f172a; }
  .text-slate-600 { color: #475569; }
  .bg-zinc-950 { background-color: #09090b; }
  .text-zinc-100 { color: #f4f4f5; }

  .shadow-2xs { box-shadow: 0 1px 1px 0 rgba(0, 0, 0, 0.04); }
  .shadow-xs { box-shadow: 0 1px 2px 0 rgba(0, 0, 0, 0.05); }
  .shadow-sm { box-shadow: 0 1px 3px 0 rgba(0, 0, 0, 0.1), 0 1px 2px -1px rgba(0, 0, 0, 0.1); }
  .shadow-md { box-shadow: 0 4px 6px -1px rgba(0, 0, 0, 0.1), 0 2px 4px -2px rgba(0, 0, 0, 0.1); }
  .backdrop-blur-md { backdrop-filter: blur(12px); -webkit-backdrop-filter: blur(12px); }
  .transition-transform { transition: transform 150ms cubic-bezier(0.4, 0, 0.2, 1); }
  .transition-colors { transition: color 150ms ease, background-color 150ms ease, border-color 150ms ease; }
  .hover\\:opacity-80:hover { opacity: 0.8; }
  .hover\\:-translate-y-0\\.5:hover { transform: translateY(-2px); }
  .focus\\:outline-none:focus { outline: none; }

  @media (min-width: 640px) {
    .sm\\:hidden { display: none; }
    .sm\\:flex { display: flex; }
    .sm\\:inline-flex { display: inline-flex; }
    .sm\\:inline { display: inline; }
    .sm\\:grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .sm\\:grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
    .sm\\:p-8 { padding: 2rem; }
    .sm\\:text-4xl { font-size: 2.25rem; line-height: 2.5rem; }
  }

  @media (min-width: 768px) {
    .md\\:hidden { display: none; }
    .md\\:flex { display: flex; }
    .md\\:grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
    .md\\:grid-cols-4 { grid-template-columns: repeat(4, minmax(0, 1fr)); }
    .md\\:col-span-2 { grid-column: span 2 / span 2; }
  }

  @media (min-width: 1024px) {
    .lg\\:grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .lg\\:grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
}
`.trim();
