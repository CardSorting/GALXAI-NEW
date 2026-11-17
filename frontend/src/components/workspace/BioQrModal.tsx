// [LAYER: UI]
import { useEffect, useMemo, useRef, useState } from "react";
import { Check, Copy, Download, Nfc, UserPlus } from "lucide-react";
import { Button } from "@/components/ui/Button";
import { Dialog } from "@/components/ui/Dialog";
import { renderQrSvgDataUri } from "@/lib/qr-svg";
import { resolveBackendOrigin, resolveBackendPath } from "@/lib/site-urls";

export interface BioQrTarget {
  label: string;
  url: string;
  linkId?: string;
  publishedSlug?: string;
}

interface BioQrModalProps {
  target: BioQrTarget | null;
  onClose: () => void;
}

export function BioQrModal({ target, onClose }: BioQrModalProps) {
  const [trackScans, setTrackScans] = useState(false);
  const [copied, setCopied] = useState(false);
  const [nfcStatus, setNfcStatus] = useState<string | null>(null);
  const [writingNfc, setWritingNfc] = useState(false);
  const nfcAbortRef = useRef<AbortController | null>(null);
  const hasWebNfc = typeof window !== "undefined" && "NDEFReader" in window;

  useEffect(() => {
    setCopied(false);
    setNfcStatus(null);
    setWritingNfc(false);
    return () => {
      nfcAbortRef.current?.abort();
      nfcAbortRef.current = null;
    };
  }, [target?.url, target?.linkId]);

  const canTrack = Boolean(
    target?.publishedSlug && target?.linkId && !target.url.startsWith("mailto:"),
  );

  const buildChannelUrl = (via: "qr" | "nfc") => {
    if (!target) return "";
    const origin = resolveBackendOrigin();
    if (target.publishedSlug && target.linkId && !target.url.startsWith("mailto:")) {
      return trackScans
        ? `${origin}/v1/cms/sites/${encodeURIComponent(target.publishedSlug)}/go/${encodeURIComponent(target.linkId)}?via=${via}`
        : target.url;
    }
    if (target.publishedSlug && !target.linkId) {
      return trackScans ? `${target.url}?via=${via}` : target.url;
    }
    return target.url;
  };

  const resolvedUrl = useMemo(() => buildChannelUrl("qr"), [target, trackScans]);

  const qrSrc = useMemo(() => {
    if (!resolvedUrl) return "";
    return renderQrSvgDataUri(resolvedUrl, 220);
  }, [resolvedUrl]);

  const handleDownloadPng = () => {
    if (!qrSrc || typeof document === "undefined") return;
    const img = new Image();
    img.onload = () => {
      const canvas = document.createElement("canvas");
      canvas.width = 512;
      canvas.height = 512;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;
      ctx.fillStyle = "#ffffff";
      ctx.fillRect(0, 0, 512, 512);
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 0, 0, 512, 512);
      const a = document.createElement("a");
      a.href = canvas.toDataURL("image/png");
      a.download = `${(target?.linkId || "bio").replace(/[^a-z0-9_-]+/gi, "-")}-qr.png`;
      a.click();
    };
    img.src = qrSrc;
  };

  const handleCopy = () => {
    if (!resolvedUrl || typeof navigator === "undefined" || !navigator.clipboard) return;
    void navigator.clipboard.writeText(resolvedUrl);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  };

  const handleWriteNfc = async () => {
    const nfcUrl = buildChannelUrl("nfc");
    if (!nfcUrl) return;
    if (!hasWebNfc) {
      if (typeof navigator !== "undefined" && navigator.clipboard) {
        void navigator.clipboard.writeText(nfcUrl);
      }
      setNfcStatus(`NFC URL copied (${nfcUrl}). Paste into NFC Tools or iOS Shortcuts.`);
      return;
    }
    try {
      nfcAbortRef.current?.abort();
      const controller = new AbortController();
      nfcAbortRef.current = controller;
      setWritingNfc(true);
      setNfcStatus("Hold your NFC tag near the back of your device...");
      const NdefCtor = (
        window as unknown as {
          NDEFReader: new () => {
            write: (msg: unknown, opts?: { signal?: AbortSignal }) => Promise<void>;
          };
        }
      ).NDEFReader;
      const ndef = new NdefCtor();
      await ndef.write(
        { records: [{ recordType: "url", data: nfcUrl }] },
        { signal: controller.signal },
      );
      setNfcStatus("NFC tag written ✓ Ready to tap and share.");
    } catch (err) {
      if (err instanceof Error && err.name === "AbortError") return;
      setNfcStatus(
        err instanceof Error
          ? `NFC write failed: ${err.message}`
          : "NFC write cancelled or tag not writable.",
      );
    } finally {
      nfcAbortRef.current = null;
      setWritingNfc(false);
    }
  };

  return (
    <Dialog
      open={Boolean(target)}
      onClose={onClose}
      title={target?.label ?? "Share QR Code"}
      description="Scan in person to open this link directly on any phone."
      maxWidthClass="max-w-sm"
    >
      <div className="flex flex-col items-center gap-4 text-center">
        <div className="rounded-2xl border border-border bg-white p-3.5 shadow-sm">
          {qrSrc && (
            <img
              src={qrSrc}
              alt={`QR code for ${target?.label ?? "link"}`}
              width={220}
              height={220}
              className="block h-[220px] w-[220px]"
            />
          )}
        </div>

        <p className="w-full break-all rounded-lg border border-border bg-muted/40 px-3 py-2 font-mono text-[11px] text-muted-foreground">
          {resolvedUrl}
        </p>

        {canTrack && (
          <label className="flex items-center gap-2 text-xs text-muted-foreground cursor-pointer select-none">
            <input
              type="checkbox"
              checked={trackScans}
              onChange={(e) => setTrackScans(e.target.checked)}
              className="rounded border-border text-primary focus:ring-primary"
            />
            <span>Count QR scans in Visitor Analytics</span>
          </label>
        )}

        <div className="flex w-full flex-wrap items-center justify-center gap-2">
          <Button variant="primary" size="sm" onClick={handleCopy} className="gap-1.5 flex-1">
            {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
            <span>{copied ? "Copied" : "Copy Link"}</span>
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={() => void handleWriteNfc()}
            disabled={writingNfc}
            className="gap-1.5 flex-1"
          >
            <Nfc className="h-3.5 w-3.5 text-primary" />
            <span>{hasWebNfc ? (writingNfc ? "Hold Tag…" : "Write NFC") : "Copy NFC URL"}</span>
          </Button>
          <a
            href={qrSrc}
            download={`${(target?.linkId || "bio").replace(/[^a-z0-9_-]+/gi, "-")}-qr.svg`}
            className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:border-primary/40"
          >
            <Download className="h-3.5 w-3.5" />
            <span>SVG</span>
          </a>
          <Button
            variant="outline"
            size="sm"
            onClick={handleDownloadPng}
            className="gap-1.5 flex-1"
          >
            <Download className="h-3.5 w-3.5" />
            <span>PNG</span>
          </Button>
          {target?.publishedSlug && (
            <a
              href={resolveBackendPath(
                `/v1/cms/sites/${encodeURIComponent(target.publishedSlug)}/contact.vcf`,
              )}
              download={`${target.publishedSlug}.vcf`}
              className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-border bg-card px-3 py-1.5 text-xs font-medium text-foreground hover:border-primary/40"
            >
              <UserPlus className="h-3.5 w-3.5" />
              <span>vCard</span>
            </a>
          )}
        </div>
        <p className="text-[11px] text-muted-foreground" aria-live="polite">
          {nfcStatus ??
            (hasWebNfc
              ? "NFC ready: tap Write NFC to program a physical card or sticker."
              : "Direct Web NFC requires Android Chrome; use Copy NFC URL for iOS Shortcuts / NFC Tools.")}
        </p>
      </div>
    </Dialog>
  );
}
