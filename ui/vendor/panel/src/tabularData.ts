const MAX_SOURCE_BYTES = 1_000_000;
const MAX_ROWS = 2_000;
const MAX_COLUMNS = 128;
const MAX_CELL_LENGTH = 16_384;

export interface TabularData {
  headers: string[];
  rows: string[][];
}

/** Bounded RFC-4180-style CSV/TSV reader; it never evaluates cell contents. */
export function parseDelimitedData(source: string, delimiter: "," | "\t"): TabularData {
  if (new TextEncoder().encode(source).byteLength > MAX_SOURCE_BYTES) throw new Error("Table exceeds the 1 MB limit");
  const rows: string[][] = [];
  let row: string[] = [];
  let cell = "";
  let quoted = false;
  let closedQuote = false;
  const input = source.replace(/^\uFEFF/, "");

  const pushCell = () => {
    if (cell.length > MAX_CELL_LENGTH) throw new Error("Table cell exceeds the 16 KB limit");
    row.push(cell);
    if (row.length > MAX_COLUMNS) throw new Error("Table exceeds the 128 column limit");
    cell = "";
    closedQuote = false;
  };
  const pushRow = () => {
    pushCell();
    if (row.some((value) => value.length > 0)) {
      rows.push(row);
      if (rows.length > MAX_ROWS + 1) throw new Error("Table exceeds the 2,000 row limit");
    }
    row = [];
  };

  for (let index = 0; index < input.length; index += 1) {
    const character = input[index] as string;
    if (quoted) {
      if (character === '"') {
        if (input[index + 1] === '"') { cell += '"'; index += 1; }
        else { quoted = false; closedQuote = true; }
      } else cell += character;
      continue;
    }
    if (closedQuote && character !== delimiter && character !== "\r" && character !== "\n" && character !== " " && character !== "\t") {
      throw new Error("Unexpected character after a quoted cell");
    }
    if (character === '"' && cell.length === 0 && !closedQuote) { quoted = true; continue; }
    if (character === delimiter) { pushCell(); continue; }
    if (character === "\r" || character === "\n") {
      if (character === "\r" && input[index + 1] === "\n") index += 1;
      pushRow();
      continue;
    }
    if (!closedQuote) cell += character;
  }
  if (quoted) throw new Error("Unclosed quoted cell");
  if (cell.length > 0 || row.length > 0) pushRow();
  if (rows.length === 0) return { headers: [], rows: [] };

  const width = Math.max(...rows.map((entry) => entry.length));
  const headerRow = rows[0] as string[];
  const headers = Array.from({ length: width }, (_, index) => headerRow[index]?.trim() || `Column ${index + 1}`);
  const body = rows.slice(1).map((entry) => Array.from({ length: width }, (_, index) => entry[index] ?? ""));
  return { headers, rows: body };
}
