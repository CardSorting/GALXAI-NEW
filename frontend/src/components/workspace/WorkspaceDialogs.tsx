// [LAYER: UI]
import { ProjectKnowledgeDialog } from "@/components/workspace/ProjectKnowledgeDialog";
import { PublishDialog } from "@/components/workspace/PublishDialog";
import { VersionHistoryDrawer } from "@/components/workspace/VersionHistoryDrawer";
import { buildAppUrl } from "@/lib/domain-utils";
import type { BuilderApp, PublishedState } from "@/types/galxai";

interface WorkspaceDialogsProps {
  app: BuilderApp;
  apps: BuilderApp[];
  historyOpen: boolean;
  onCloseHistory: () => void;
  knowledgeOpen: boolean;
  onCloseKnowledge: () => void;
  publishOpen: boolean;
  onClosePublish: () => void;
  onSelectVersion: (appId: string, version: number) => void;
  onToggleBookmarkVersion: (appId: string, version: number) => void;
  onUpdateKnowledge: (appId: string, knowledge: string) => void;
  onPublishApp: (appId: string, published: PublishedState) => Promise<PublishedState> | void;
  onUnpublishApp: (appId: string) => void;
  onOpenSnapshot: () => void;
  onToast: (opts: { title: string; description?: string; tone?: "success" | "info" | "error" }) => void;
}

export function WorkspaceDialogs({
  app,
  apps,
  historyOpen,
  onCloseHistory,
  knowledgeOpen,
  onCloseKnowledge,
  publishOpen,
  onClosePublish,
  onSelectVersion,
  onToggleBookmarkVersion,
  onUpdateKnowledge,
  onPublishApp,
  onUnpublishApp,
  onOpenSnapshot,
  onToast,
}: WorkspaceDialogsProps) {
  return (
    <>
      <VersionHistoryDrawer
        open={historyOpen}
        onClose={onCloseHistory}
        app={app}
        onSelectVersion={(v) => {
          onSelectVersion(app.id, v);
          onCloseHistory();
        }}
        onToggleBookmark={(v) => onToggleBookmarkVersion(app.id, v)}
      />

      <ProjectKnowledgeDialog
        open={knowledgeOpen}
        onClose={onCloseKnowledge}
        initialValue={app.knowledge ?? ""}
        onSave={(k) => {
          onUpdateKnowledge(app.id, k);
          onToast({
            title: "Project knowledge saved",
            description: "Instructions will apply to future turns.",
            tone: "success",
          });
        }}
      />

      <PublishDialog
        open={publishOpen}
        onClose={onClosePublish}
        app={app}
        takenSlugs={apps
          .filter((other) => other.id !== app.id && other.published?.isPublished)
          .map((other) => other.published!.slug)}
        onPublish={async (pub) => {
          const synced = await onPublishApp(app.id, pub);
          const resolved = synced ?? pub;
          onToast({
            title: "App published",
            description: `Live at ${resolved.publishedUrl || buildAppUrl(resolved.slug, resolved.customDomain)}`,
            tone: "success",
          });
        }}
        onUnpublish={() => {
          onUnpublishApp(app.id);
          onToast({ title: "App unpublished", tone: "info" });
        }}
        onOpenSnapshot={onOpenSnapshot}
      />
    </>
  );
}
