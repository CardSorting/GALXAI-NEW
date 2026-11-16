// [LAYER: UI]
import { useMemo, useState } from "react";
import { ChevronDown, ChevronUp, Eye, Globe, Search } from "lucide-react";
import {
  ALL_CMS_LOCALE_CODES,
  CMS_LOCALES,
  getCmsLocaleSpec,
  normalizeCmsLocale,
} from "@/lib/cms-i18n";
import type { MicroThemeConfig } from "@/lib/micro-cms-sync";
import { cn } from "@/lib/utils";
import type { CmsPageOverlay } from "@/types/galxai";

interface CmsLocaleSettingsCardProps {
  theme: MicroThemeConfig;
  pages?: CmsPageOverlay[];
  previewLocale?: string;
  onUpdateTheme: (patch: Partial<MicroThemeConfig>) => void;
  onSelectPreviewLocale?: (locale: string) => void;
}

export function CmsLocaleSettingsCard({
  theme,
  pages = [],
  previewLocale,
  onUpdateTheme,
  onSelectPreviewLocale,
}: CmsLocaleSettingsCardProps) {
  const [manageOpen, setManageOpen] = useState(false);
  const [filter, setFilter] = useState("");

  const enabledCodes = useMemo(
    () =>
      theme.enabledLocales?.length
        ? theme.enabledLocales
        : [...ALL_CMS_LOCALE_CODES],
    [theme.enabledLocales],
  );
  const defaultCode = normalizeCmsLocale(theme.defaultLocale);
  const totalPages = Math.max(pages.length, 1);

  const filteredCatalog = useMemo(() => {
    const q = filter.trim().toLowerCase();
    if (!q) return CMS_LOCALES;
    return CMS_LOCALES.filter(
      (l) =>
        l.nativeName.toLowerCase().includes(q) ||
        l.englishName.toLowerCase().includes(q) ||
        l.code.toLowerCase().includes(q),
    );
  }, [filter]);

  const toggleLocale = (code: string) => {
    const base = theme.enabledLocales?.length
      ? [...theme.enabledLocales]
      : [...ALL_CMS_LOCALE_CODES];
    const exists = base.includes(code);
    let next = exists ? base.filter((c) => c !== code) : [...base, code];
    if (next.length === 0) next = [defaultCode];
    onUpdateTheme({ enabledLocales: next });
  };

  return (
    <div className="space-y-2.5 rounded-xl border border-border bg-background-lighter/60 p-3.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs font-semibold text-foreground inline-flex items-center gap-1.5">
          <Globe className="h-3.5 w-3.5 text-primary" />
          <span>Languages ({enabledCodes.length}/19)</span>
        </span>
        <div className="flex items-center gap-1">
          <button
            type="button"
            onClick={() =>
              onUpdateTheme({ enabledLocales: [...ALL_CMS_LOCALE_CODES] })
            }
            className="rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
          >
            All 19
          </button>
          <button
            type="button"
            onClick={() => {
              onUpdateTheme({ defaultLocale: "en", enabledLocales: ["en"] });
              onSelectPreviewLocale?.("en");
            }}
            className="rounded-md border border-border bg-card px-2 py-0.5 text-[10px] font-medium text-muted-foreground hover:text-foreground cursor-pointer"
          >
            EN only
          </button>
          <button
            type="button"
            aria-expanded={manageOpen}
            onClick={() => setManageOpen((v) => !v)}
            className="inline-flex items-center gap-1 rounded-md border border-primary/35 bg-primary/10 px-2 py-0.5 text-[10px] font-semibold text-primary cursor-pointer"
          >
            <span>Manage</span>
            {manageOpen ? (
              <ChevronUp className="h-3 w-3" />
            ) : (
              <ChevronDown className="h-3 w-3" />
            )}
          </button>
        </div>
      </div>

      <div className="flex items-center justify-between gap-2 text-[11px]">
        <span className="text-muted-foreground">Default Locale</span>
        <select
          aria-label="Default site language"
          value={defaultCode}
          onChange={(e) => {
            const nextDefault = e.target.value;
            const current = theme.enabledLocales ?? [...ALL_CMS_LOCALE_CODES];
            const nextEnabled = current.includes(nextDefault)
              ? current
              : [nextDefault, ...current];
            onUpdateTheme({
              defaultLocale: nextDefault,
              enabledLocales: nextEnabled,
            });
            onSelectPreviewLocale?.(nextDefault);
          }}
          className="rounded-md border border-border bg-card px-2 py-1 text-[11px] text-foreground"
        >
          {CMS_LOCALES.map((loc) => (
            <option key={loc.code} value={loc.code}>
              {loc.nativeName} ({loc.code})
            </option>
          ))}
        </select>
      </div>

      {/* Coverage summary for active non-default languages */}
      {pages.length > 0 && (
        <div className="space-y-1">
          {enabledCodes
            .filter((code) => code !== defaultCode)
            .slice(0, manageOpen ? enabledCodes.length : 4)
            .map((code) => {
              const spec = getCmsLocaleSpec(code);
              const translatedCount = pages.filter(
                (p) => Boolean(p.translations?.[spec.code]?.title?.trim()),
              ).length;
              const pct = Math.round((translatedCount / totalPages) * 100);
              const isPreviewing = previewLocale === spec.code;
              return (
                <div
                  key={spec.code}
                  className="flex items-center justify-between gap-2 rounded-lg border border-border/60 bg-card/70 px-2.5 py-1 text-[10px]"
                >
                  <span className="font-medium text-foreground truncate min-w-[96px]">
                    {spec.nativeName}
                    {spec.rtl ? " · RTL" : ""}
                  </span>
                  <div className="flex flex-1 items-center gap-1.5">
                    <div className="h-1.5 flex-1 rounded-full bg-muted overflow-hidden">
                      <div
                        className={cn(
                          "h-full rounded-full transition-all",
                          pct === 100 ? "bg-emerald-500" : "bg-primary/70",
                        )}
                        style={{ width: `${Math.max(pct, 6)}%` }}
                      />
                    </div>
                    <span className="font-mono text-muted-foreground shrink-0">
                      {translatedCount}/{pages.length}
                    </span>
                  </div>
                  {onSelectPreviewLocale && (
                    <button
                      type="button"
                      onClick={() => onSelectPreviewLocale(spec.code)}
                      title={`Preview site in ${spec.nativeName}`}
                      className={cn(
                        "inline-flex items-center gap-0.5 rounded px-1.5 py-0.5 text-[10px] font-medium cursor-pointer",
                        isPreviewing
                          ? "bg-primary text-primary-foreground"
                          : "bg-muted text-muted-foreground hover:text-foreground",
                      )}
                    >
                      <Eye className="h-2.5 w-2.5" />
                      <span>Preview</span>
                    </button>
                  )}
                </div>
              );
            })}
        </div>
      )}

      {/* Expandable searchable 19-locale picker */}
      {manageOpen && (
        <div className="space-y-2 border-t border-border/60 pt-2">
          <div className="relative">
            <Search className="pointer-events-none absolute left-2 top-1/2 h-3 w-3 -translate-y-1/2 text-muted-foreground" />
            <input
              type="search"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
              placeholder="Filter 19 languages (e.g. 日本語, Arabic, fr)..."
              aria-label="Filter supported languages"
              className="w-full rounded-md border border-border bg-card py-1 pl-6 pr-2 text-[11px] text-foreground focus:border-primary focus:outline-none"
            />
          </div>
          <div className="flex flex-wrap gap-1.5 max-h-40 overflow-y-auto">
            {filteredCatalog.map((loc) => {
              const enabled = enabledCodes.includes(loc.code);
              return (
                <button
                  key={loc.code}
                  type="button"
                  aria-pressed={enabled}
                  onClick={() => toggleLocale(loc.code)}
                  className={cn(
                    "rounded-full border px-2 py-0.5 text-[10px] font-medium transition-colors cursor-pointer",
                    enabled
                      ? "border-primary/50 bg-primary/10 text-foreground"
                      : "border-border bg-card text-muted-foreground opacity-70 hover:opacity-100",
                  )}
                >
                  {loc.nativeName}
                  {loc.rtl ? " · RTL" : ""}
                </button>
              );
            })}
          </div>
        </div>
      )}
    </div>
  );
}
