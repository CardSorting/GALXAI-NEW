// [LAYER: UI]
import { Copy, Eye, Globe, Sparkles, Trash2 } from "lucide-react";
import { ALL_CMS_LOCALE_CODES, getCmsLocaleSpec } from "@/lib/cms-i18n";

interface CmsPageTranslationBarProps {
  enabledLocales?: string[];
  defaultLocale?: string;
  editingLocale: string;
  translatedKeys: string[];
  hasOverride: boolean;
  onChangeLocale: (locale: string) => void;
  onCopyBase: () => void;
  onAskAiTranslate: () => void;
  onPreviewLocale: () => void;
  onClearTranslation: () => void;
}

export function CmsPageTranslationBar({
  enabledLocales,
  defaultLocale,
  editingLocale,
  translatedKeys,
  hasOverride,
  onChangeLocale,
  onCopyBase,
  onAskAiTranslate,
  onPreviewLocale,
  onClearTranslation,
}: CmsPageTranslationBarProps) {
  const list =
    enabledLocales && enabledLocales.length > 0
      ? enabledLocales
      : ALL_CMS_LOCALE_CODES;
  const defSpec = getCmsLocaleSpec(defaultLocale);
  const isTranslation = editingLocale !== "base";

  return (
    <div className="space-y-2 rounded-lg border border-border bg-muted/25 px-3 py-2 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 text-[11px] font-medium text-muted-foreground">
          <Globe className="h-3.5 w-3.5 text-primary" />
          <span>Editing copy language</span>
          {translatedKeys.length > 0 && (
            <span className="rounded-full bg-primary/10 px-1.5 py-0.5 text-[10px] text-primary">
              {translatedKeys.length} translated
            </span>
          )}
        </div>
        <select
          aria-label="Editing page copy language"
          value={editingLocale}
          onChange={(e) => onChangeLocale(e.target.value)}
          className="rounded-md border border-border bg-card px-2 py-1 text-[11px] text-foreground"
        >
          <option value="base">Base ({defSpec.nativeName})</option>
          {list.map((code) => {
            const spec = getCmsLocaleSpec(code);
            const has = translatedKeys.includes(spec.code);
            return (
              <option key={spec.code} value={spec.code}>
                {spec.nativeName} ({spec.code}){has ? " ✓" : ""}
              </option>
            );
          })}
        </select>
      </div>
      {isTranslation && (
        <div className="flex flex-wrap items-center justify-between gap-1.5 border-t border-border/50 pt-1.5">
          <div className="flex flex-wrap items-center gap-1">
            <button
              type="button"
              onClick={onCopyBase}
              className="inline-flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 cursor-pointer"
            >
              <Copy className="h-2.5 w-2.5" />
              <span>Copy Base Text</span>
            </button>
            <button
              type="button"
              onClick={onAskAiTranslate}
              className="inline-flex items-center gap-1 rounded-md border border-primary/35 bg-primary/10 px-2 py-0.5 text-[10px] font-semibold text-primary hover:bg-primary/15 cursor-pointer"
            >
              <Sparkles className="h-2.5 w-2.5" />
              <span>Translate with AI</span>
            </button>
            <button
              type="button"
              onClick={onPreviewLocale}
              className="inline-flex items-center gap-1 rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium text-foreground hover:border-primary/40 cursor-pointer"
            >
              <Eye className="h-2.5 w-2.5" />
              <span>Live Preview</span>
            </button>
          </div>
          {hasOverride && (
            <button
              type="button"
              onClick={onClearTranslation}
              className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 text-[10px] text-muted-foreground hover:text-destructive cursor-pointer"
            >
              <Trash2 className="h-2.5 w-2.5" />
              <span>Clear</span>
            </button>
          )}
        </div>
      )}
    </div>
  );
}
