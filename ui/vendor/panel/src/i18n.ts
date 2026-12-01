/**
 * The panel's words in the person's language (`spec/13` section 1: a host writes its own words, saying the same things).
 * Two locales ship: pt-BR and en. No provider or model name appears (L13); the model's work is "asking the AI" (R-13.22, L28).
 */

export type Locale = "pt-BR" | "en";

export interface Strings {
  title: string;
  subtitle: string;
  newConversation: string;
  history: string;
  collapse: string;
  expand: string;
  edgeLabel: string;
  edgeBusy: string;
  context: string;
  placeholder: string;
  hint: string;
  send: string;
  capture: string;
  speak: string;
  noCapture: string;
  noVoice: string;
  stop: string;
  noStop: string;
  sendingFor: string;
  steps: string;
  stepAsking: string;
  stepThinking: string;
  stepFailed: string;
  stepControl: string;
  stepStopping: string;
  stopStepRunning: string;
  person: string;
  lumi: string;
  failedTitle: string;
  failedBody: string;
  stoppedTitle: string;
  stoppedBody: string;
  codeLabel: string;
  emptyHint: string;
  notReady: string;
  notReadyCredential: string;
  notReadyRoute: string;
  historyTitle: string;
  historyEmpty: string;
  historyBack: string;
  historyMessages: string;
  readOnly: string;
  trace: string;
  counter: string;
  ok: string;
  running: string;
  failed: string;
  cmdNoStop: string;
  cmdNoDebug: string;
  cmdHelpLine: string;
  cmdHelpUsage: string;
  cmdNewLine: string;
  cmdNewUsage: string;
  cmdStopLine: string;
  cmdStopUsage: string;
  cmdSetupLine: string;
  cmdSetupUsage: string;
  cmdDebugLine: string;
  cmdDebugUsage: string;
  cmdUnknown: string;
  mentionUnknown: string;
  cmdNoSetup: string;
  cmdNoTurn: string;
  cmdDebugOn: string;
  cmdDebugOff: string;
  cmdListTitle: string;
  cmdAliases: string;
  cmdUsage: string;
  cmdNotFromAi: string;
  cmdListLabel: string;
  cmdFailed: string;
  cmdStopped: string;
}

export const STRINGS: Record<Locale, Strings> = {
  "pt-BR": {
    title: "Lumi",
    subtitle: "Assistente de IA",
    newConversation: "Nova conversa",
    history: "Histórico",
    collapse: "Recolher a Lumi",
    expand: "Abrir Lumi",
    edgeLabel: "Lumi",
    edgeBusy: "Lumi está trabalhando",
    context: "Contexto",
    placeholder: "Pergunte ou peça um ajuste…",
    hint: "Enter envia, Shift+Enter quebra a linha",
    send: "Enviar",
    capture: "Capturar a janela",
    speak: "Falar",
    noCapture: "A captura não está disponível neste app.",
    noVoice: "A voz não está disponível neste app.",
    stop: "Parar",
    noStop: "Este app não permite parar a execução.",
    sendingFor: "Enviando há {s} s",
    steps: "Etapas",
    stepAsking: "Pergunta enviada",
    stepThinking: "Perguntando à IA",
    stepFailed: "falhou",
    stepControl: "Você pressionou Parar",
    stepStopping: "Parando a execução",
    stopStepRunning: "Parando a execução",
    person: "Você",
    lumi: "Lumi",
    failedTitle: "A resposta não foi concluída",
    failedBody: "Nada foi alterado. Envie de novo para tentar.",
    stoppedTitle: "Execução interrompida",
    stoppedBody: "Você parou a execução. Nada foi alterado.",
    codeLabel: "Código",
    emptyHint: "Pergunte sobre a página aberta. Lumi lê pelas ferramentas do app e nunca aplica uma mudança sem a sua confirmação.",
    notReady: "Lumi ainda não está pronta neste dispositivo.",
    notReadyCredential: "falta a credencial da plataforma",
    notReadyRoute: "falta a rota de inferência",
    historyTitle: "Histórico de conversas",
    historyEmpty: "Nenhuma conversa anterior.",
    historyBack: "Voltar à conversa",
    historyMessages: "{n} mensagens",
    readOnly: "Conversa anterior, somente leitura. Use Nova conversa para perguntar.",
    trace: "Ferramenta",
    counter: "{n}/{max}",
    ok: "concluída",
    running: "em andamento",
    failed: "falhou",
    cmdNoStop: "Este aplicativo não permite parar a execução.",
    cmdNoDebug: "Este aplicativo não tem a visão de diagnósticos.",
    cmdHelpLine: "Lista os comandos",
    cmdHelpUsage: "/help [comando]",
    cmdNewLine: "Começa uma nova conversa",
    cmdNewUsage: "/new",
    cmdStopLine: "Para o turno em andamento",
    cmdStopUsage: "/stop",
    cmdSetupLine: "Abre a tela de configuração do aplicativo",
    cmdSetupUsage: "/setup",
    cmdDebugLine: "Mostra os diagnósticos completos",
    cmdDebugUsage: "/debug [mensagem]",
    cmdUnknown: "Comando desconhecido: /{name} · /help lista os comandos",
    mentionUnknown: "O app ou agente mencionado não foi encontrado ou não está disponível. Revise a menção e tente novamente.",
    cmdNoSetup: "Este aplicativo não tem uma tela de configuração.",
    cmdNoTurn: "Nenhum turno em andamento.",
    cmdDebugOn: "Diagnósticos completos ligados.",
    cmdDebugOff: "Diagnósticos completos desligados.",
    cmdListTitle: "Comandos",
    cmdAliases: "Apelidos",
    cmdUsage: "Uso",
    cmdNotFromAi: "Resposta do aplicativo, não da IA",
    cmdListLabel: "Comandos",
    cmdFailed: "O comando /{name} falhou.",
    cmdStopped: "Parada pedida.",
  },
  en: {
    title: "Lumi",
    subtitle: "AI assistant",
    newConversation: "New conversation",
    history: "History",
    collapse: "Collapse Lumi",
    expand: "Open Lumi",
    edgeLabel: "Lumi",
    edgeBusy: "Lumi is working",
    context: "Context",
    placeholder: "Ask, or request an adjustment…",
    hint: "Enter sends, Shift+Enter breaks the line",
    send: "Send",
    capture: "Capture the window",
    speak: "Speak",
    noCapture: "Capture is not available in this app.",
    noVoice: "Voice is not available in this app.",
    stop: "Stop",
    noStop: "This app cannot stop a running turn.",
    sendingFor: "Sending for {s} s",
    steps: "Steps",
    stepAsking: "Question sent",
    stepThinking: "Asking the AI",
    stepFailed: "failed",
    stepControl: "You pressed Stop",
    stepStopping: "Stopping the run",
    stopStepRunning: "Stopping the run",
    person: "You",
    lumi: "Lumi",
    failedTitle: "The answer was not completed",
    failedBody: "Nothing was changed. Send again to retry.",
    stoppedTitle: "Run stopped",
    stoppedBody: "You stopped the run. Nothing was changed.",
    codeLabel: "Code",
    emptyHint: "Ask about the open page. Lumi reads through the app's tools and never applies a change without your confirmation.",
    notReady: "Lumi is not ready on this device yet.",
    notReadyCredential: "the platform credential is missing",
    notReadyRoute: "the inference route is missing",
    historyTitle: "Conversation history",
    historyEmpty: "No earlier conversation.",
    historyBack: "Back to the conversation",
    historyMessages: "{n} messages",
    readOnly: "Earlier conversation, read only. Use New conversation to ask.",
    trace: "Tool",
    counter: "{n}/{max}",
    ok: "done",
    running: "running",
    failed: "failed",
    cmdNoStop: "Stopping is not available in this app.",
    cmdNoDebug: "The diagnostics view is not available in this app.",
    cmdHelpLine: "Lists the commands",
    cmdHelpUsage: "/help [command]",
    cmdNewLine: "Starts a new conversation",
    cmdNewUsage: "/new",
    cmdStopLine: "Stops the running turn",
    cmdStopUsage: "/stop",
    cmdSetupLine: "Opens the app's setup screen",
    cmdSetupUsage: "/setup",
    cmdDebugLine: "Shows the full diagnostics",
    cmdDebugUsage: "/debug [message]",
    cmdUnknown: "Unknown command: /{name} · /help lists the commands",
    mentionUnknown: "The mentioned app or agent was not found or is unavailable. Check the mention and try again.",
    cmdNoSetup: "This app has no setup screen.",
    cmdNoTurn: "No turn is running.",
    cmdDebugOn: "Full diagnostics on.",
    cmdDebugOff: "Full diagnostics off.",
    cmdListTitle: "Commands",
    cmdAliases: "Aliases",
    cmdUsage: "Usage",
    cmdNotFromAi: "From the app, not from the AI",
    cmdListLabel: "Commands",
    cmdFailed: "The command /{name} failed.",
    cmdStopped: "Stop requested.",
  },
};

/** Fills `{name}` slots of a string. */
export function fill(text: string, values: Record<string, string | number>): string {
  return text.replace(/\{(\w+)\}/g, (_, k: string) => String(values[k] ?? ""));
}
