/**
 * The Lumi panel of the `graphical` profile (`spec/13` sections 3 to 5, 7 and 9; `spec/22` sections 3 and 4).
 *
 * Drawn here, the states a C0 host reaches (S09, S10 of `spec/13` section 5): Idle, Thinking (F12), Tool activity (F13),
 * Failed (F14) and Stopped (F15), with the header, the context line, the messages, the activity lane, the composer, the
 * history and the edge tab. Not drawn yet, listed in `README.md`: the cards, enrollment and the gate states, agent sessions,
 * pairing, memory, tasks and the other host surfaces.
 *
 * Requirements embodied: R-13.3 (a column, never over the screens), R-13.4 (416 px), R-13.5 (the edge tab), R-13.7 (anatomy),
 * R-13.8 (tokens only), R-13.13 (type), R-13.14 (accessibility), R-13.15 (S09, S10), R-13.16 (states as words), R-13.22
 * (step copy), R-22.4 (no reasoning text, no timer-driven progress), R-22.14 (the lane), R-22.18, R-22.22, R-22.46, L28,
 * R-13.34 (the note of the app), and the PROPOSED `26` section 22.5 (a host's note, Q-26.26) behind the flag `q-26-26`.
 */
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import * as activity from "./activity";
import { buildRegistry, find, parse, suggest, type Command } from "./commands";
import { CANCELLED_CODE, type HostMention, type HostStatus, type PanelHost } from "./host";
import { fill, STRINGS, type Locale } from "./i18n";
import { AgentIcon, CameraIcon, CheckIcon, CollapseIcon, CrossIcon, HistoryIcon, MicrophoneIcon, RobotIcon } from "./icons";
import { Markdown } from "./Markdown";
import { RichContent } from "./RichContent";
import { LUMI_CORE_VERSION } from "./version";
import type { LumiContentBlock } from "./contentContracts";

/** The composer's character limit (R-13.7). */
export const MAX_CHARS = 4000;

export interface Message {
  id: number;
  role: "person" | "lumi" | "notice";
  text: string;
  contentBlocks?: LumiContentBlock[];
  /** The tool traces of the turn, kept under the answer (R-13.7). */
  traces: { tool: string; ok: boolean }[];
  /** A turn that ended without an answer: its code; `stopped` when the person stopped it (S10). */
  failure?: { code: string; stopped: boolean };
  /** A note of the app handed by the host (PROPOSED, `spec/26` section 22.5, Q-26.26): its id, the host's mark and its picture. */
  note?: { id: string; mark?: string; image?: { src: string; alt: string } };
}

export interface Conversation {
  id: number;
  title: string;
  messages: Message[];
}

/** PROPOSED rules drawn only when their flag is on; every flag is off by default (`core/README.md`). */
export interface PanelFlags {
  /** The host's note of the app (`spec/26` section 22.5, Q-26.26). */
  "q-26-26"?: boolean;
  /** App and agent mentions (`spec/26` section 26.4, Q-26.39), off until decided. */
  "q-26-39"?: boolean;
}

export interface LumiPanelProps {
  host: PanelHost;
  /** PROPOSED rules drawn only when their flag is on; off by default (`core/README.md`). */
  flags?: PanelFlags;
  locale?: Locale;
  /** The context badge: what Lumi is looking at (R-13.7, "Context line"). Omitted, no badge. */
  context?: string;
  /** Labels a tool id in the person's language; the id itself when absent (L28: only what an event records). */
  toolLabel?: (tool: string) => string;
  /** Starts collapsed to the edge tab. */
  defaultCollapsed?: boolean;
}

interface Turn {
  steps: activity.Step[];
  elapsed: number;
}

let nextMessage = 1;
let nextConversation = 1;

/** `Lumi/Activity step` (`spec/13` section 2): a chip with its words and its status as a glyph and a word (R-13.16). */
function StepChip({ step, label, t }: { step: activity.Step; label: string; t: (typeof STRINGS)["en"] }) {
  const outgoing = step.kind === "asking" || step.kind === "control";
  const words = step.status === "failed" ? `${label} — ${t.stepFailed}` : label;
  return (
    <li className={`lumi-step lumi-step--${step.status}${outgoing ? " lumi-step--out" : ""}`} data-kind={step.kind} data-status={step.status}>
      <span>{words}</span>
      {step.status === "running" ? (
        <span aria-label={t.running}>…</span>
      ) : step.status === "ok" ? (
        <CheckIcon className="lumi-step__glyph lumi-step__glyph--ok" role="img" aria-label={t.ok} aria-hidden={false} />
      ) : (
        <CrossIcon className="lumi-step__glyph lumi-step__glyph--err" role="img" aria-label={t.failed} aria-hidden={false} />
      )}
    </li>
  );
}

/** A picture is drawn only from a base64 PNG or JPEG data URL or a `blob:` URL (Q-26.26); any other source is not. */
const DRAWABLE_IMAGE = /^(data:image\/(png|jpeg);base64,|blob:)/;

export function LumiPanel({ host, flags, locale = "en", context, toolLabel = (x) => x, defaultCollapsed = false }: LumiPanelProps) {
  const t = STRINGS[locale];
  const [collapsed, setCollapsedState] = useState(defaultCollapsed);
  const [view, setView] = useState<"chat" | "history">("chat");
  const [messages, setMessages] = useState<Message[]>([]);
  const [past, setPast] = useState<Conversation[]>([]);
  const [viewing, setViewing] = useState<Conversation | null>(null);
  const [draft, setDraft] = useState("");
  const [turn, setTurn] = useState<Turn | null>(null);
  const [status, setStatus] = useState<HostStatus | null>(null);
  const turnRef = useRef<Turn | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const [debugOn, setDebugOn] = useState(false);
  const [listClosed, setListClosed] = useState(false);
  const [active, setActive] = useState(0);
  const [mentionCatalog, setMentionCatalog] = useState<HostMention[]>([]);
  const [mentionClosed, setMentionClosed] = useState(false);
  const mentionsOn = flags?.["q-26-39"] === true;
  const registry = useMemo(() => buildRegistry(host, t), [host, t]);

  const update = useCallback((fn: (t: Turn | null) => Turn | null) => {
    turnRef.current = fn(turnRef.current);
    setTurn(turnRef.current);
  }, []);

  useEffect(() => {
    let live = true;
    host.status().then((s) => live && setStatus(s), () => undefined);
    return () => {
      live = false;
    };
  }, [host]);

  useEffect(() => {
    if (!mentionsOn) { setMentionCatalog([]); return; }
    let live = true;
    void host.mentions?.().then((items) => live && setMentionCatalog(items.filter((m) => m.available)), () => undefined);
    return () => { live = false; };
  }, [host, mentionsOn]);

  // The lane is drawn only from progress events (R-22.4); no timer appends a step (R-22.46).
  useEffect(
    () => host.onProgress((e) => update((cur) => (cur ? { ...cur, steps: activity.fold(cur.steps, e) } : cur))),
    [host, update],
  );

  // The host's notes of the app (PROPOSED, `26` section 22.5, Q-26.26): read only with the flag on, and they go to the
  // current conversation, never to one being read. Nothing here is sent (R-13.34).
  const notesOn = flags?.["q-26-26"] === true;
  useEffect(() => {
    if (!notesOn || !host.onNote) return;
    return host.onNote((e) => {
      if (e.kind === "remove") {
        setMessages((m) => m.filter((x) => x.note?.id !== e.id));
        return;
      }
      const { id, text, mark, image } = e.note;
      const note = { id, ...(mark !== undefined ? { mark } : {}), ...(image ? { image } : {}) };
      setMessages((m) =>
        m.some((x) => x.note?.id === id)
          ? m.map((x) => (x.note?.id === id ? { ...x, text, note } : x))
          : [...m, { id: nextMessage++, role: "notice", text, traces: [], note }],
      );
    });
  }, [host, notesOn]);

  // The elapsed time counts the clock; it is never drawn as progress (R-13.22).
  const running = turn !== null;
  useEffect(() => {
    if (!running) return;
    const started = Date.now();
    const id = window.setInterval(() => update((cur) => (cur ? { ...cur, elapsed: Math.floor((Date.now() - started) / 1000) } : cur)), 1000);
    return () => window.clearInterval(id);
  }, [running, update]);

  useEffect(() => {
    endRef.current?.scrollIntoView?.({ block: "end" });
  }, [messages, turn?.steps.length, view]);

  const setCollapsed = (value: boolean) => {
    setCollapsedState(value);
    host.setCollapsed?.(value);
  };

  /** A local line of the panel, never sent and never a turn (R-13.29). */
  const say = (text: string) => setMessages((m) => [...m, { id: nextMessage++, role: "notice", text, traces: [] }]);

  async function runCommand(command: Command, args: string) {
    switch (command.core) {
      case "help": {
        const one = args ? find(registry, args) : undefined;
        if (args && !one) return say(fill(t.cmdUnknown, { name: args.replace(/^\//, "") }));
        if (one) {
          const aliases = one.aliases.length ? `\n\n${t.cmdAliases}: ${one.aliases.map((a) => `\`/${a}\``).join(", ")}` : "";
          return say(`\`/${one.name}\` ${one.line}\n\n${t.cmdUsage}: \`${one.usage}\`${aliases}`);
        }
        const rowsText = registry.commands.map((c) => `- \`/${c.name}\` ${c.line}${c.aliases.length ? ` (${c.aliases.map((a) => "/" + a).join(", ")})` : ""}`);
        return say(`**${t.cmdListTitle}**\n\n${rowsText.join("\n")}`);
      }
      case "new":
        return newConversation();
      case "stop":
        if (!host.stop || !host.capabilities.stop) return say(t.cmdNoStop);
        if (!turnRef.current) return say(t.cmdNoTurn);
        return stop();
      case "setup":
        if (!host.openSetup) return say(t.cmdNoSetup);
        try {
          await host.openSetup();
        } catch {
          say(fill(t.cmdFailed, { name: command.name }));
        }
        return;
      case "debug": {
        if (!host.setDebug) return say(t.cmdNoDebug);
        if (!args) {
          const next = !debugOn;
          host.setDebug?.(next);
          setDebugOn(next);
          return say(next ? t.cmdDebugOn : t.cmdDebugOff);
        }
        if (turnRef.current) return;
        const before = debugOn;
        host.setDebug?.(true);
        try {
          await sendTurn(args);
        } finally {
          host.setDebug?.(before);
        }
        return;
      }
      default:
        try {
          const out = await command.run?.(args);
          if (typeof out === "string" && out) say(out);
        } catch {
          say(fill(t.cmdFailed, { name: command.name }));
        }
    }
  }

  async function send() {
    const raw = draft.trim();
    if (!raw || viewing) return;
    const parsed = parse(registry, raw);
    if (parsed.type !== "text") {
      setDraft("");
      setListClosed(false);
      setMessages((m) => [...m, { id: nextMessage++, role: "person", text: raw, traces: [] }]);
      if (parsed.type === "unknown") say(fill(t.cmdUnknown, { name: parsed.name }));
      else await runCommand(parsed.command, parsed.args);
      inputRef.current?.focus();
      return;
    }
    if (turnRef.current) return;
    const mentions = mentionsOn ? [...parsed.text.matchAll(/@(?<kind>app|agent)\/(?<id>[^\s]*)/g)] : [];
    const refs = mentions.map((m) =>
      mentionCatalog.find((entry) => entry.kind === m.groups?.kind && entry.id === m.groups?.id),
    );
    if (refs.some((m) => !m) || mentions.some((m) => !/^[A-Za-z0-9._-]+$/.test(m.groups?.id ?? ""))) {
      say(t.mentionUnknown); return;
    }
    setDraft("");
    await sendTurn(parsed.text, refs as HostMention[]);
  }

  async function sendTurn(text: string, mentions: HostMention[] = []) {
    setMessages((m) => [...m, { id: nextMessage++, role: "person", text, traces: [] }]);
    update(() => ({ steps: activity.begin(), elapsed: 0 }));
    let answer: Awaited<ReturnType<PanelHost["send"]>>;
    try {
      answer = await host.send(text, mentions);
    } catch {
      answer = { kind: "failure", code: "host.internal_error" };
    }
    const ended = turnRef.current as Turn | null;
    const traces = activity.traces(ended?.steps ?? []);
    const reply: Message =
      answer.kind === "text"
        ? { id: nextMessage++, role: "lumi", text: answer.text, ...(answer.content_blocks ? { contentBlocks: answer.content_blocks } : {}), traces }
        : { id: nextMessage++, role: "lumi", text: "", traces, failure: { code: answer.code, stopped: answer.code === CANCELLED_CODE } };
    update(() => null);
    setMessages((m) => [...m, reply]);
    inputRef.current?.focus();
  }

  async function stop() {
    if (!turnRef.current || !host.stop || !host.capabilities.stop) return;
    update((cur) => (cur ? { ...cur, steps: activity.pressStop(cur.steps) } : cur));
    try {
      await host.stop();
    } catch {
      /* the turn's own end settles the lane */
    }
  }

  function newConversation() {
    if (turnRef.current) return;
    // A note of the app is not stored in the conversation's history and "Nova conversa" clears it (R-13.34).
    const current = viewing ? null : messages.filter((m) => m.role !== "notice");
    if (current && current.length > 0) {
      const first = current.find((m) => m.role === "person")?.text ?? "";
      setPast((p) => [{ id: nextConversation++, title: first.slice(0, 60), messages: current }, ...p]);
    }
    setMessages([]);
    setViewing(null);
    setView("chat");
    setDraft("");
  }

  const slash = /^\/([^\s/]*)$/.exec(draft);
  const rows = slash && !listClosed ? suggest(registry, slash[1] ?? "") : [];
  const listOpen = rows.length > 0;
  const mentionMatch = /(?:^|\s)@(app|agent)\/([^\s]*)$/.exec(draft);
  const mentionRows = mentionMatch && !mentionClosed
    ? mentionCatalog.filter((m) => m.kind === mentionMatch[1] && m.id.toLowerCase().startsWith((mentionMatch[2] ?? "").toLowerCase())).slice(0, 8)
    : [];
  const mentionsOpen = mentionRows.length > 0;
  const activeRow = Math.min(active, Math.max(rows.length - 1, 0));
  const complete = (c: Command) => {
    setDraft(`/${c.name} `);
    setActive(0);
    inputRef.current?.focus();
  };

  function onKey(e: KeyboardEvent<HTMLTextAreaElement>) {
    if (mentionsOpen) {
      const row = mentionRows[Math.min(active, mentionRows.length - 1)];
      if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); setActive((active + (e.key === "ArrowDown" ? 1 : mentionRows.length - 1)) % mentionRows.length); return; }
      if (e.key === "Escape") { e.preventDefault(); setMentionClosed(true); return; }
      if (e.key === "Tab" && row) { e.preventDefault(); completeMention(row); return; }
    }
    if (listOpen) {
      const row = rows[activeRow] as Command;
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        setActive((activeRow + (e.key === "ArrowDown" ? 1 : rows.length - 1)) % rows.length);
        return;
      }
      if (e.key === "Escape") {
        e.preventDefault();
        setListClosed(true);
        return;
      }
      // Enter on a name typed in full sends it; on a partial name it completes (R-13.33).
      const typed = (slash?.[1] ?? "").toLowerCase();
      const exact = typed === row.name || row.aliases.includes(typed);
      if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey && !exact)) {
        e.preventDefault();
        complete(row);
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void send();
    }
  }

  function completeMention(entry: HostMention) {
    setDraft((d) => d.replace(/@(app|agent)\/[^\s]*$/, `@${entry.kind}/${entry.id} `));
    setActive(0);
    inputRef.current?.focus();
  }

  function onPanelKey(e: KeyboardEvent<HTMLElement>) {
    if (e.key === "Escape" && !e.defaultPrevented) setCollapsed(true);
  }

  const stepLabel = (s: activity.Step): string =>
    s.kind === "asking" ? t.stepAsking
    : s.kind === "thinking" ? t.stepThinking
    : s.kind === "control" ? t.stepControl
    : s.kind === "stopping" ? t.stepStopping
    : s.kind === "error" ? (s.code ?? "")
    : toolLabel(s.tool ?? "");

  if (collapsed) {
    return (
      <>
        <button
          type="button"
          className={`lumi-edge-tab${running ? " lumi-edge-tab--busy" : ""}`}
          aria-expanded={false}
          aria-label={t.expand}
          title={running ? t.edgeBusy : t.expand}
          onClick={() => setCollapsed(false)}
        >
          <AgentIcon />
          <span className="lumi-edge-tab__label">{t.edgeLabel}</span>
        </button>
        <span className="lumi-sr" role="status" aria-live="polite">
          {running ? t.edgeBusy : ""}
        </span>
      </>
    );
  }

  const shown = viewing ? viewing.messages : messages;
  const missing: string[] = status ? [...(status.credential ? [] : [t.notReadyCredential]), ...(status.route ? [] : [t.notReadyRoute])] : [];
  const hostCan = host.capabilities;

  return (
    <aside className="lumi-panel" role="complementary" aria-label={t.title} onKeyDown={onPanelKey}>
      <header className="lumi-header">
        <AgentIcon className="lumi-header__icon" />
        <div className="lumi-header__titles">
          <h2 className="lumi-header__title">{t.title}</h2>
          <span className="lumi-header__subtitle">{t.subtitle}</span>
          <span className="lumi-header__version" aria-label={`Lumi Core version ${LUMI_CORE_VERSION}`} title={`Lumi Core version ${LUMI_CORE_VERSION}`}>Lumi Core v{LUMI_CORE_VERSION}</span>
        </div>
        <div className="lumi-header__actions">
          <button type="button" className="lumi-btn lumi-btn--ghost" onClick={newConversation} disabled={running}>
            {t.newConversation}
          </button>
          <button
            type="button"
            className="lumi-icon-btn"
            aria-label={t.history}
            title={t.history}
            aria-pressed={view === "history"}
            onClick={() => setView((v) => (v === "history" ? "chat" : "history"))}
          >
            <HistoryIcon />
          </button>
          <button type="button" className="lumi-icon-btn lumi-collapse" aria-label={t.collapse} title={t.collapse} onClick={() => setCollapsed(true)}>
            <CollapseIcon />
          </button>
        </div>
      </header>

      {context ? (
        <div className="lumi-context">
          <span className="lumi-badge lumi-badge--neutral">{context}</span>
        </div>
      ) : null}

      {view === "history" ? (
        <section className="lumi-history" aria-label={t.historyTitle}>
          <h3 className="lumi-history__title">{t.historyTitle}</h3>
          {past.length === 0 ? (
            <p className="lumi-hint">{t.historyEmpty}</p>
          ) : (
            <ul className="lumi-history__list">
              {past.map((c) => (
                <li key={c.id}>
                  <button
                    type="button"
                    className="lumi-history__item"
                    onClick={() => {
                      setViewing(c);
                      setView("chat");
                    }}
                  >
                    <span className="lumi-history__name">{c.title}</span>
                    <span className="lumi-history__meta">{fill(t.historyMessages, { n: c.messages.length })}</span>
                  </button>
                </li>
              ))}
            </ul>
          )}
          <button type="button" className="lumi-btn lumi-btn--ghost" onClick={() => setView("chat")}>
            {t.historyBack}
          </button>
        </section>
      ) : (
        <section className="lumi-messages" aria-live="polite" aria-label={t.title}>
          {shown.length === 0 && !turn ? <p className="lumi-hint">{t.emptyHint}</p> : null}
          {missing.length > 0 && shown.length === 0 ? (
            <p className="lumi-notice lumi-notice--info" role="status">
              {t.notReady} ({missing.join("; ")})
            </p>
          ) : null}
          {shown.map((m) =>
            m.role === "notice" ? (
              <div key={m.id} className="lumi-notice lumi-notice--info lumi-local" data-role="notice" role="note">
                <span className="lumi-local__mark">{t.cmdNotFromAi}</span>
                {m.note ? (
                  <>
                    {m.note.mark ? <span className="lumi-local__mark">{m.note.mark}</span> : null}
                    {m.note.image && DRAWABLE_IMAGE.test(m.note.image.src) ? (
                      <img className="lumi-local__image" src={m.note.image.src} alt={m.note.image.alt} />
                    ) : null}
                    <p className="lumi-local__text">{m.text}</p>
                  </>
                ) : (
                  <Markdown text={m.text} />
                )}
              </div>
            ) : m.role === "person" ? (
              <div key={m.id} className="lumi-msg lumi-msg--person" data-role="person">
                {m.text}
              </div>
            ) : (
              <div key={m.id} className="lumi-answer" data-role="lumi">
                {m.text || m.contentBlocks?.length ? (
                  <div className="lumi-msg lumi-msg--lumi">
                    <RichContent text={m.text} blocks={m.contentBlocks} locale={locale} />
                  </div>
                ) : null}
                {m.traces.length > 0 ? (
                  <ul className="lumi-traces" aria-label={t.trace}>
                    {m.traces.map((tr, i) => (
                      <li key={i} className="lumi-chip">
                        {tr.ok ? <CheckIcon className="lumi-step__glyph lumi-step__glyph--ok" /> : <CrossIcon className="lumi-step__glyph lumi-step__glyph--err" />}
                        <span>{toolLabel(tr.tool)}</span>
                      </li>
                    ))}
                  </ul>
                ) : null}
                {m.failure ? (
                  <div className={`lumi-callout${m.failure.stopped ? " lumi-callout--stopped" : ""}`} role="group" data-state={m.failure.stopped ? "stopped" : "failed"}>
                    <strong className="lumi-callout__title">{m.failure.stopped ? t.stoppedTitle : t.failedTitle}</strong>
                    <span>{m.failure.stopped ? t.stoppedBody : t.failedBody}</span>
                    <span>
                      {t.codeLabel}: <code className="lumi-code">{m.failure.code}</code>
                    </span>
                  </div>
                ) : null}
              </div>
            ),
          )}
          {turn ? (
            <div className="lumi-lane" role="group" aria-label={t.steps}>
              <div className="lumi-lane__head">
                <RobotIcon className="lumi-lane__robot" />
                <span className="lumi-lane__elapsed">{fill(t.sendingFor, { s: turn.elapsed })}</span>
                <button
                  type="button"
                  className="lumi-btn lumi-btn--ghost"
                  aria-disabled={!hostCan.stop}
                  title={hostCan.stop ? t.stop : t.noStop}
                  onClick={() => void stop()}
                >
                  {t.stop}
                  {!hostCan.stop ? <span className="lumi-sr"> — {t.noStop}</span> : null}
                </button>
              </div>
              <ol className="lumi-lane__steps">
                {turn.steps.map((s) => (
                  <StepChip key={s.id} step={s} label={stepLabel(s)} t={t} />
                ))}
              </ol>
            </div>
          ) : null}
          <div ref={endRef} />
        </section>
      )}

      {viewing && view === "chat" ? (
        <div className="lumi-composer">
          <p className="lumi-notice lumi-notice--info">{t.readOnly}</p>
        </div>
      ) : (
        <form
          className="lumi-composer"
          onSubmit={(e: FormEvent) => {
            e.preventDefault();
            void send();
          }}
        >
          {mentionsOpen ? (
            <ul id="lumi-mentions" className="lumi-commands" role="listbox" aria-label="Apps y agentes">
              {mentionRows.map((m, i) => <li key={`${m.kind}/${m.id}`} role="option" aria-selected={i === active} className="lumi-commands__row" onMouseDown={(e) => { e.preventDefault(); completeMention(m); }}>
                <code className="lumi-code lumi-commands__name">@{m.kind}/{m.id}</code><span className="lumi-commands__line">{m.label}</span>
              </li>)}
            </ul>
          ) : listOpen ? (
            <ul id="lumi-commands" className="lumi-commands" role="listbox" aria-label={t.cmdListLabel}>
              {rows.map((c, i) => (
                <li
                  key={c.name}
                  id={`lumi-command-${i}`}
                  role="option"
                  aria-selected={i === activeRow}
                  className="lumi-commands__row"
                  onMouseDown={(e) => {
                    e.preventDefault();
                    complete(c);
                  }}
                >
                  <code className="lumi-code lumi-commands__name">/{c.name}</code>
                  <span className="lumi-commands__line">{c.line}</span>
                </li>
              ))}
            </ul>
          ) : null}
          <textarea
            ref={inputRef}
            className="lumi-textarea"
            value={draft}
            maxLength={MAX_CHARS}
            placeholder={t.placeholder}
            aria-label={t.placeholder}
            onChange={(e) => {
              setDraft(e.target.value.slice(0, MAX_CHARS));
              setListClosed(false);
              setMentionClosed(false);
              setActive(0);
            }}
            aria-autocomplete="list"
            aria-controls={mentionsOpen ? "lumi-mentions" : listOpen ? "lumi-commands" : undefined}
            aria-activedescendant={mentionsOpen ? undefined : listOpen ? `lumi-command-${activeRow}` : undefined}
            onKeyDown={onKey}
          />
          <div className="lumi-composer__footer">
            <span className="lumi-composer__counter">{fill(t.counter, { n: draft.length, max: MAX_CHARS })}</span>
            <span className="lumi-composer__hint">{t.hint}</span>
            <button
              type="button"
              className="lumi-icon-btn"
              aria-label={t.capture}
              aria-disabled={!hostCan.capture}
              title={hostCan.capture ? t.capture : t.noCapture}
            >
              <CameraIcon />
            </button>
            <button
              type="button"
              className="lumi-icon-btn"
              aria-label={t.speak}
              aria-disabled={!hostCan.voice}
              title={hostCan.voice ? t.speak : t.noVoice}
            >
              <MicrophoneIcon />
            </button>
            <button type="submit" className="lumi-btn lumi-btn--accent" disabled={draft.trim() === "" || (running && parse(registry, draft).type === "text")}>
              {t.send}
            </button>
          </div>
        </form>
      )}
    </aside>
  );
}

