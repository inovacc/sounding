import { Prism } from "prism-react-renderer";

const aliases: Record<string, string> = {
  bash: "shell", sh: "shell", shell: "shell", zsh: "shell",
  csharp: "clike", cs: "clike", dotnet: "clike",
  js: "javascript", node: "javascript", jsx: "jsx",
  py: "python", python3: "python",
  md: "markdown", mdx: "markdown",
  ts: "typescript", tsx: "tsx",
  yml: "yaml",
  html: "markup", xml: "markup", svg: "markup",
  plaintext: "plain", text: "plain", txt: "plain",
};

/** Normalize common fence identifiers and guard Prism from languages it has not loaded. */
export function resolveCodeLanguage(input: string): { label: string; language: string } {
  const label = input.trim().toLowerCase().replace(/^language-/, "");
  const normalized = aliases[label] ?? label;
  const grammar = Prism.languages[normalized];
  const loaded = grammar !== null && typeof grammar === "object";
  return { label: label || "plain", language: loaded ? normalized : "plain" };
}
