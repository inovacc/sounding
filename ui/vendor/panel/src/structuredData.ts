const MAX_STRUCTURED_CHARS = 1_000_000;
const MAX_XML_DEPTH = 64;
const MAX_XML_NODES = 5_000;

const STRUCTURED_LANGUAGES = new Set(["json", "jsonc", "json5", "yaml", "toml", "xml"]);

export function isStructuredLanguage(language: string): boolean {
  return STRUCTURED_LANGUAGES.has(language);
}

function parseXml(source: string): unknown {
  if (/<!\s*(DOCTYPE|ENTITY)\b/i.test(source)) {
    throw new SyntaxError("DOCTYPE and entity declarations are not supported in the XML tree view.");
  }
  const document = new DOMParser().parseFromString(source, "application/xml");
  const error = document.querySelector("parsererror");
  if (error) throw new SyntaxError((error.textContent ?? "Invalid XML").slice(0, 512));

  let visited = 0;
  const convert = (element: Element, depth: number): unknown => {
    visited += 1;
    const attributes = Object.fromEntries(Array.from(element.attributes, (attribute) => [attribute.name, attribute.value]));
    const children = Array.from(element.children);
    const text = Array.from(element.childNodes)
      .filter((node) => node.nodeType === Node.TEXT_NODE || node.nodeType === Node.CDATA_SECTION_NODE)
      .map((node) => node.textContent ?? "")
      .join("")
      .trim();
    return {
      name: element.tagName,
      ...(Object.keys(attributes).length ? { attributes } : {}),
      ...(text ? { text } : {}),
      ...(children.length ? { children: (() => {
        const result: unknown[] = [];
        for (const child of children) {
          if (depth >= MAX_XML_DEPTH || visited >= MAX_XML_NODES) {
            result.push("[XML tree limit reached]");
            break;
          }
          result.push(convert(child, depth + 1));
        }
        return result;
      })() } : {}),
    };
  };
  if (!document.documentElement || document.documentElement.localName === "parsererror") throw new SyntaxError("XML has no document element.");
  return convert(document.documentElement, 0);
}

/** Parses a bounded structured source using format-aware parsers; never executes or normalizes source text. */
export async function parseStructuredData(source: string, language: string): Promise<unknown> {
  if (new TextEncoder().encode(source).byteLength > MAX_STRUCTURED_CHARS) throw new RangeError("Structured document exceeds the 1 MB display limit.");
  switch (language) {
    case "json":
      return JSON.parse(source) as unknown;
    case "jsonc": {
      const { parse, printParseErrorCode } = await import("jsonc-parser");
      const errors: { error: number; offset: number; length: number }[] = [];
      const value = parse(source, errors, { allowTrailingComma: true, disallowComments: false });
      if (errors.length) {
        const first = errors[0]!;
        throw new SyntaxError(`${printParseErrorCode(first.error)} at offset ${first.offset}`);
      }
      return value as unknown;
    }
    case "json5": {
      const JSON5 = await import("json5");
      return JSON5.parse(source) as unknown;
    }
    case "yaml": {
      const { parseDocument } = await import("yaml");
      const document = parseDocument(source, { stringKeys: true, schema: "core", uniqueKeys: true });
      if (document.errors.length) throw document.errors[0];
      return document.toJS({ maxAliasCount: 20 }) as unknown;
    }
    case "toml": {
      const { parse } = await import("smol-toml");
      return parse(source, { integersAsBigInt: "asNeeded", unsafeKeyBehaviour: "throw" }) as unknown;
    }
    case "xml":
      return parseXml(source);
    default:
      throw new TypeError(`Unsupported structured format: ${language}`);
  }
}
