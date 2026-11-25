/** Sounding host adapter for Lumi Core's canonical rich content renderer. */
import { useCallback } from "react";
import { RichContent, type ArtifactSaveRequest, type LumiContentBlock, type RendererRegistryManifest, type RichContentLocale } from "panel";
import { api } from "./api";

export function LumiMarkdown({ text, blocks, locale = "es", rendererRegistry, conversationId, messageId, author, onArtifactSaved }: {
  text: string;
  blocks?: LumiContentBlock[];
  locale?: RichContentLocale;
  rendererRegistry?: RendererRegistryManifest;
  conversationId: string;
  messageId: string;
  author: "assistant" | "user";
  onArtifactSaved?: (block: LumiContentBlock) => void;
}) {
  const resolveContentRef = useCallback(async (id: string) => {
    return api.lumiArtifactRead(id);
  }, []);
  const saveArtifact = useCallback(async (request: ArtifactSaveRequest) => {
    const id = crypto.randomUUID();
    const extension = request.language.replace(/[^a-z0-9_-]/gi, "") || "txt";
    const filename = request.filename || `artifact.${extension}`;
    const artifact = await api.lumiArtifactCreate({
      id,
      workspace_id: "sounding-local",
      conversation_id: conversationId,
      message_id: messageId,
      author: author === "user" ? "person" : "assistant",
      mime_type: request.mime_type,
      filename,
      content: request.content,
      draft: true,
      metadata_json: JSON.stringify({ source: "lumi-chat", language: request.language }),
      audit_json: JSON.stringify({ action: "create", source: "lumi-chat" }),
    });
    const block: LumiContentBlock = {
      id: `artifact-ref-${artifact.id}`,
      schema_version: 1,
      type: request.language.startsWith("json") ? "json" : "code",
      mime_type: artifact.mime_type,
      language: request.language,
      content: null,
      content_ref: artifact.id,
      metadata: { artifact_id: artifact.id, filename: artifact.filename || filename, source: "sounding-local", checksum: artifact.checksum },
      capabilities: { copy: true, edit: true, export: true, preview: true, execute: false },
    };
    onArtifactSaved?.(block);
    return { id: artifact.id, filename: artifact.filename, current_revision: artifact.current_revision };
  }, [author, conversationId, messageId, onArtifactSaved]);
  const updateArtifact = useCallback((id: string, expectedRevision: number, content: string) =>
    api.lumiArtifactUpdate(id, expectedRevision, "person", content, JSON.stringify({ action: "update", source: "lumi-chat" })), []);
  const compareArtifact = useCallback((id: string, leftRevision: number, rightRevision: number) =>
    api.lumiArtifactCompare(id, leftRevision, rightRevision), []);
  const restoreArtifact = useCallback((id: string, expectedRevision: number, restoreRevision: number) =>
    api.lumiArtifactRestore(id, expectedRevision, restoreRevision, "person"), []);
  const validateArtifact = useCallback((id: string) => api.lumiArtifactValidate(id), []);
  const exportArtifact = useCallback((id: string) => api.lumiArtifactExport(id), []);

  return <RichContent
    text={text}
    blocks={blocks}
    locale={locale}
    rendererRegistry={rendererRegistry}
    resolveContentRef={resolveContentRef}
    onSaveArtifact={saveArtifact}
    onUpdateArtifact={updateArtifact}
    onCompareArtifact={compareArtifact}
    onRestoreArtifact={restoreArtifact}
    onValidateArtifact={validateArtifact}
    onExportArtifact={exportArtifact}
  />;
}
