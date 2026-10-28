// Walk Sounding's top-level views in a real WebView2 instance, inspect basic
// render/layout signals and save screenshots. This script reads and navigates
// the UI only; it never invokes commands that write to the index or git repos.
//
// Start the app with WebView2's debug port enabled, then run `npm run selfcheck`
// from ui/. See README.md for the exact Windows command.
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = dirname(fileURLToPath(import.meta.url));
const out = resolve(process.env.OUT ?? `${root}/../out/selfcheck`);
const port = process.env.CDP_PORT ?? "9222";
const views = ["Historial", "Cambios", "Archivos", "Conocimiento", "Hallazgos", "Métricas", "Esfuerzo"];
const sleep = (ms) => new Promise((resolveSleep) => setTimeout(resolveSleep, ms));
mkdirSync(out, { recursive: true });

const deadline = Date.now() + 60_000;
let page;
while (!page && Date.now() < deadline) {
  try {
    const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then((response) => response.json());
    page = targets.find((target) => target.type === "page" && target.webSocketDebuggerUrl);
  } catch {
    await sleep(500);
  }
}
if (!page) throw new Error(`No encontré un WebView2 en el puerto ${port}.`);

const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolveOpen, rejectOpen) => {
  socket.addEventListener("open", resolveOpen, { once: true });
  socket.addEventListener("error", rejectOpen, { once: true });
});
let nextId = 0;
const pending = new Map();
const consoleErrors = [];
socket.addEventListener("message", (event) => {
  const message = JSON.parse(event.data);
  if (message.method === "Runtime.consoleAPICalled" && ["error", "assert"].includes(message.params.type)) {
    consoleErrors.push((message.params.args ?? []).map((arg) => arg.value ?? arg.description ?? arg.type).join(" ").slice(0, 400));
  }
  if (message.method === "Runtime.exceptionThrown") {
    consoleErrors.push(message.params.exceptionDetails?.exception?.description ?? "Error JavaScript sin descripción");
  }
  if (!message.id) return;
  const waiter = pending.get(message.id);
  if (!waiter) return;
  pending.delete(message.id);
  clearTimeout(waiter.timer);
  if (message.error) waiter.reject(new Error(JSON.stringify(message.error)));
  else waiter.resolve(message.result);
});
function send(method, params = {}) {
  const id = ++nextId;
  return new Promise((resolveReply, rejectReply) => {
    const timer = setTimeout(() => {
      if (!pending.has(id)) return;
      pending.delete(id);
      rejectReply(new Error(`${method} timed out`));
    }, 30_000);
    pending.set(id, { resolve: resolveReply, reject: rejectReply, timer });
    socket.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const result = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(result.exceptionDetails.exception?.description ?? "Falló la evaluación de la vista");
  return result.result.value;
}
await send("Page.enable");
await send("Runtime.enable");
await send("Log.enable").catch(() => {});
const readyBy = Date.now() + 30_000;
while (Date.now() < readyBy && !(await evaluate(`!!document.querySelector('.window .tab.active')`))) await sleep(250);
if (!(await evaluate(`!!document.querySelector('.window .tab.active')`))) throw new Error("La aplicación no terminó de dibujar sus pestañas.");

const initialView = await evaluate(`document.querySelector('.tab.active')?.textContent?.trim() ?? null`);
const lumiWasOpen = await evaluate(`!!document.querySelector('.lumi')`);
const initialRepo = await evaluate(`document.querySelector('.repo-row.selected .name')?.textContent?.trim() ?? null`);
const captures = [];
const findings = [];
const requestedRepo = process.env.SELFCHECK_REPOSITORY;
if (requestedRepo) {
  const selected = await evaluate(`(() => {
    const row = [...document.querySelectorAll('.repo-row')].find((item) => item.querySelector('.name')?.textContent?.trim() === ${JSON.stringify(requestedRepo)});
    row?.click();
    return !!row;
  })()`);
  if (!selected) findings.push({ view: "global", kind: "repository-selection", detail: `No encontré el repositorio ${requestedRepo}.` });
  else await sleep(600);
}
for (const view of views) {
  try {
    const clicked = await evaluate(`(() => {
      const button = [...document.querySelectorAll('.tab')].find((item) => item.textContent.trim() === ${JSON.stringify(view)});
      button?.click();
      return !!button;
    })()`);
    if (!clicked) {
      findings.push({ view, kind: "missing-view", detail: "No encontré el control de esta pestaña." });
      continue;
    }
    await sleep(view === "Esfuerzo" ? 4000 : view === "Conocimiento" ? 5000 : 700);
    if (view === "Conocimiento") {
      const graphReadyBy = Date.now() + 20_000;
      while (Date.now() < graphReadyBy) {
        const graphReady = await evaluate(`(() => {
          const doc = document.querySelector('iframe.understand-anything-frame')?.contentDocument;
          return !doc || doc.querySelectorAll('.react-flow__node').length > 0 || doc.body.innerText.includes('Invalid local knowledge graph');
        })()`);
        if (graphReady) break;
        await sleep(250);
      }
    }
    const metrics = await evaluate(`(() => ({
      active: document.querySelector('.tab.active')?.textContent?.trim() ?? null,
      textLength: document.querySelector('.workbench')?.innerText?.trim().length ?? 0,
      errorText: [...document.querySelectorAll('.workbench .err')].find((item) => !item.closest('.files'))?.innerText?.trim() ?? '',
      horizontalOverflow: document.documentElement.scrollWidth > document.documentElement.clientWidth,
      title: document.querySelector('.repo-header')?.innerText?.trim() ?? '',
      hostTheme: document.querySelector('.window')?.dataset.theme ?? null,
      knowledge: (() => {
        const frame = document.querySelector('iframe.understand-anything-frame');
        const doc = frame?.contentDocument;
        if (!doc) return null;
        return {
          theme: doc.getElementById('root')?.dataset.theme ?? null,
          background: doc.getElementById('root') ? getComputedStyle(doc.getElementById('root')).backgroundColor : null,
          emptyState: doc.body.innerText.includes('No knowledge graph loaded'),
          graphNodes: doc.querySelectorAll('.react-flow__node').length,
          graphEdges: doc.querySelectorAll('.react-flow__edge').length,
          dashboardText: doc.body.innerText.trim().slice(0, 800)
        };
      })()
    }))()`);
    if (metrics.active !== view) findings.push({ view, kind: "navigation", detail: `Pestaña activa observada: ${metrics.active ?? "ninguna"}.` });
    if (metrics.textLength === 0) findings.push({ view, kind: "empty-render", detail: "El área de trabajo no contiene texto visible." });
    if (metrics.errorText) findings.push({ view, kind: "visible-error-state", detail: metrics.errorText });
    if (metrics.horizontalOverflow) findings.push({ view, kind: "horizontal-overflow", detail: "El documento excede el ancho de la ventana." });
    if (view === "Conocimiento" && !metrics.knowledge) findings.push({ view, kind: "iframe-unavailable", detail: "El mapa integrado no expuso el documento del iframe." });
    if (view === "Conocimiento" && metrics.knowledge?.emptyState) findings.push({ view, kind: "graph-not-loaded", detail: `Understand Anything sigue sin recibir el grafo; tema=${metrics.knowledge.theme ?? "desconocido"}, fondo=${metrics.knowledge.background ?? "desconocido"}.` });
    if (view === "Conocimiento" && metrics.knowledge && metrics.knowledge.theme !== metrics.hostTheme) findings.push({ view, kind: "theme-mismatch", detail: `Sounding=${metrics.hostTheme ?? "desconocido"}; iframe=${metrics.knowledge.theme ?? "desconocido"}.` });
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    const file = resolve(out, `${String(captures.length + 1).padStart(2, "0")}-${view.toLowerCase().replaceAll("é", "e")}.png`);
    writeFileSync(file, Buffer.from(data, "base64"));
    captures.push({ view, file, textLength: metrics.textLength, title: metrics.title, ...(view === "Conocimiento" ? { theme: metrics.hostTheme, knowledge: metrics.knowledge } : {}) });
    if (view === "Conocimiento") {
      for (const method of ["Graphify", "CodeGraph"]) {
        await evaluate(`(() => [...document.querySelectorAll('.kb-nav button')].find((item) => item.innerText.includes(${JSON.stringify(method)}))?.click())()`);
        const readyBy = Date.now() + 15_000;
        while (Date.now() < readyBy) {
          const ready = await evaluate(`!!document.querySelector('.knowledge-method, .knowledge-method-state[role="alert"]')`);
          if (ready) break;
          await sleep(250);
        }
        await sleep(700);
        const methodMetrics = await evaluate(`(() => {
          const panel = document.querySelector('.knowledge-method');
          return {
            present: !!panel,
            nodes: panel?.querySelectorAll('.react-flow__node').length ?? 0,
            edges: panel?.querySelectorAll('.react-flow__edge').length ?? 0,
            error: panel?.querySelector('[role="alert"]')?.innerText?.trim() ?? '',
            background: panel ? getComputedStyle(panel).backgroundColor : null,
            hostBackground: getComputedStyle(document.querySelector('.window')).backgroundColor
          };
        })()`);
        if (!methodMetrics.present) findings.push({ view: method, kind: "missing-view", detail: "No se dibujó la vista del mapa." });
        else if (methodMetrics.nodes === 0) findings.push({ view: method, kind: "empty-graph", detail: methodMetrics.error || "La vista no expone nodos visibles." });
        if (methodMetrics.error) findings.push({ view: method, kind: "visible-error-state", detail: methodMetrics.error });
        if (methodMetrics.present && methodMetrics.background !== methodMetrics.hostBackground) findings.push({ view: method, kind: "theme-mismatch", detail: `Fondo del mapa=${methodMetrics.background}; fondo de Sounding=${methodMetrics.hostBackground}.` });
        const { data: methodImage } = await send("Page.captureScreenshot", { format: "png" });
        const methodFile = resolve(out, `${String(captures.length + 1).padStart(2, "0")}-${method.toLowerCase()}.png`);
        writeFileSync(methodFile, Buffer.from(methodImage, "base64"));
        captures.push({ view: method, file: methodFile, ...methodMetrics });
      }
      await evaluate(`[...document.querySelectorAll('.kb-nav button')].find((item) => item.innerText.includes('Understand Anything'))?.click()`);
    }
  } catch (error) {
    findings.push({ view, kind: "exception", detail: String(error) });
  }
}

const lumiOpened = await evaluate(`(() => {
  const open = document.querySelector('[aria-label="Abrir Lumi Agent"]');
  open?.click();
  return !!open || !!document.querySelector('.lumi');
})()`);
let lumiResult;
if (lumiOpened) {
  await sleep(500);
  const lumiPrompt = process.env.SELFCHECK_LUMI_PROMPT;
  if (lumiPrompt) {
    const prepared = await evaluate(`(() => {
      const input = document.querySelector('textarea[aria-label="Mensaje para Lumi"]');
      if (!input || input.disabled) return { ready: false, setup: !!document.querySelector('.lumi-setup') };
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value').set.call(input, ${JSON.stringify(lumiPrompt)});
      input.dispatchEvent(new Event('input', { bubbles: true }));
      return { ready: true };
    })()`);
    if (!prepared.ready) {
      findings.push({ view: "Lumi", kind: prepared.setup ? "credentials-required" : "composer-unavailable", detail: prepared.setup ? "Lumi muestra su pantalla de configuración; no se envió la pregunta." : "El cuadro de mensaje no está disponible." });
    } else {
      await sleep(120);
      await evaluate(`([...document.querySelectorAll('.lumi-buttons button')].find((button) => button.textContent.trim() === 'Enviar')?.click())`);
      const responseBy = Date.now() + 120_000;
      while (Date.now() < responseBy) {
        lumiResult = await evaluate(`(() => ({
          busy: !!document.querySelector('.lumi-msg.assistant')?.textContent?.includes('Lumi está pensando'),
          answer: [...document.querySelectorAll('.lumi-msg.assistant')].map((item) => item.innerText.trim()).filter((text) => text && text !== 'Lumi está pensando…').at(-1) ?? '',
          error: document.querySelector('.lumi-messages .err')?.innerText?.trim() ?? ''
        }))()`);
        if (lumiResult.answer || lumiResult.error) break;
        await sleep(500);
      }
      if (!lumiResult?.answer && !lumiResult?.error) findings.push({ view: "Lumi", kind: "response-timeout", detail: "Lumi no mostró una respuesta en 120 segundos." });
      else if (lumiResult.error) findings.push({ view: "Lumi", kind: "request-error", detail: lumiResult.error });
      const { data: answerImage } = await send("Page.captureScreenshot", { format: "png" });
      const answerFile = resolve(out, "08-lumi-respuesta.png");
      writeFileSync(answerFile, Buffer.from(answerImage, "base64"));
      lumiResult = { ...lumiResult, file: answerFile };
    }
  }
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  const file = resolve(out, "08-lumi.png");
  writeFileSync(file, Buffer.from(data, "base64"));
  captures.push({ view: "Lumi", file });
  if (!lumiWasOpen && !lumiPrompt) await evaluate(`document.querySelector('[aria-label="Contraer Lumi"]')?.click()`);
} else {
  findings.push({ view: "Lumi", kind: "missing-view", detail: "No encontré el panel ni el control para abrirlo." });
}

await evaluate(`document.querySelector('[aria-label="Configuración y actualizaciones"]')?.click()`);
await sleep(250);
if (await evaluate(`!!document.querySelector('[role="dialog"]')`)) {
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  const file = resolve(out, "09-configuracion.png");
  writeFileSync(file, Buffer.from(data, "base64"));
  captures.push({ view: "Configuración", file });
  await evaluate(`document.querySelectorAll('.update-dialog button') && [...document.querySelectorAll('.update-dialog button')].find((button) => button.textContent.includes('Vista previa del changelog'))?.click()`);
  await sleep(250);
  if (await evaluate(`!!document.querySelector('.update-dialog .update-notes')`)) {
    const { data: changelog } = await send("Page.captureScreenshot", { format: "png" });
    const changelogFile = resolve(out, "10-changelog.png");
    writeFileSync(changelogFile, Buffer.from(changelog, "base64"));
    captures.push({ view: "Changelog (vista previa)", file: changelogFile });
  } else {
    findings.push({ view: "Changelog", kind: "missing-view", detail: "La vista previa del changelog no se abrió." });
  }
  await evaluate(`document.querySelector('[role="dialog"] button[aria-label="Cerrar"]')?.click()`);
} else {
  findings.push({ view: "Configuración", kind: "missing-view", detail: "El panel de configuración no se abrió." });
}

if (await evaluate(`new URLSearchParams(location.search).has('splashscreen-preview')`)) {
  findings.push({ view: "Splash", kind: "preview-route-collision", detail: "La vista principal ya estaba en modo de vista previa del splash." });
} else {
  const appUrl = await evaluate("location.href");
  await send("Page.navigate", { url: `${new URL(appUrl).origin}/?splashscreen-preview=1` });
  await sleep(300);
  if (await evaluate(`!!document.querySelector('.startup-splash')`)) {
    const { data } = await send("Page.captureScreenshot", { format: "png" });
    const file = resolve(out, "11-splash.png");
    writeFileSync(file, Buffer.from(data, "base64"));
    captures.push({ view: "Splash (vista previa de desarrollo)", file });
  } else {
    findings.push({ view: "Splash", kind: "missing-view", detail: "La vista previa del splash no se dibujó." });
  }
  await send("Page.navigate", { url: appUrl });
  await sleep(700);
}

if (initialView) {
  await evaluate(`[...document.querySelectorAll('.tab')].find((item) => item.textContent.trim() === ${JSON.stringify(initialView)})?.click()`);
}
if (initialRepo) {
  await evaluate(`(() => {
    const row = [...document.querySelectorAll('.repo-row')].find((item) => item.querySelector('.name')?.textContent?.trim() === ${JSON.stringify(initialRepo)});
    row?.click();
  })()`);
}
if (consoleErrors.length) findings.push({ view: "global", kind: "javascript-errors", detail: consoleErrors });
const report = { generatedAt: new Date().toISOString(), captures, findings, ...(process.env.SELFCHECK_LUMI_PROMPT ? { lumiQuestion: process.env.SELFCHECK_LUMI_PROMPT, lumiResponse: lumiResult ?? null } : {}) };
writeFileSync(resolve(out, "report.json"), JSON.stringify(report, null, 2));
socket.close();
console.log(`Capturas: ${captures.length} · observaciones: ${findings.length} · informe: ${resolve(out, "report.json")}`);
