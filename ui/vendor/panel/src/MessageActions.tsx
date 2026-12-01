import { useState } from "react";
import type { RichContentLocale } from "./RichContent";
import "./message-actions.css";

const copyWords: Record<RichContentLocale, { group: string; copy: string; copied: string; failed: string }> = {
  en: { group: "Message actions", copy: "Copy message", copied: "Message copied.", failed: "Could not copy the message." },
  es: { group: "Acciones del mensaje", copy: "Copiar mensaje", copied: "Mensaje copiado.", failed: "No se pudo copiar el mensaje." },
  "pt-BR": { group: "Ações da mensagem", copy: "Copiar mensagem", copied: "Mensagem copiada.", failed: "Não foi possível copiar a mensagem." },
};

/** Shared, capability-driven message actions. The host supplies only actions it can authorize and perform. */
export function MessageActions({ locale = "en", onCopy, actions = [] }: {
  locale?: RichContentLocale;
  onCopy?: () => Promise<void>;
  actions?: { id: string; label: string; onSelect: () => void | Promise<void>; disabled?: boolean }[];
}) {
  const words = copyWords[locale];
  const [copyState, setCopyState] = useState<"idle" | "copied" | "failed">("idle");

  async function copy() {
    if (!onCopy) return;
    setCopyState("idle");
    try {
      await onCopy();
      setCopyState("copied");
    } catch {
      setCopyState("failed");
    }
  }

  if (!onCopy && actions.length === 0) return null;
  return <div className="lumi-message-actions" role="group" aria-label={words.group}>
    {onCopy && <button type="button" onClick={() => void copy()}>{words.copy}</button>}
    {actions.map((action) => <button key={action.id} type="button" disabled={action.disabled} onClick={() => void action.onSelect()}>{action.label}</button>)}
    {copyState !== "idle" && <span role="status" aria-live="polite">{copyState === "copied" ? words.copied : words.failed}</span>}
  </div>;
}
