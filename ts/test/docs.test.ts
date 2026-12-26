// The documents show only code the compiler has seen: every block of
// TypeScript in them is, to the letter, one of the examples in
// test/docs, which are type-checked with the rest of the tests, and
// some of which run.
//
// An example is what lies between a comment `// #region name` and the
// next `// #endregion`, without the indentation the lines share: a
// fragment may be inside a function there.

import { expect, test } from "bun:test";
import { readFileSync, readdirSync } from "node:fs";

const ROOT = new URL("../../", import.meta.url).pathname;
const EXAMPLES = new URL("docs/", import.meta.url).pathname;
/** The documents whose code is checked, from the repository's root. */
const DOCUMENTS = ["docs/sdk.md", "docs/widget-reference.md", "ts/README.md"];

/** `lines` without the indentation they share, and without blank lines
 * at either end. */
function dedent(lines: readonly string[]): string {
  const indents = lines
    .filter((line) => line.trim() !== "")
    .map((line) => line.length - line.trimStart().length);
  const shared = Math.min(...indents);
  return lines
    .map((line) => line.slice(shared))
    .join("\n")
    .trim();
}

/** The examples in `source`, by name. Throws if a region is not closed,
 * or is opened inside another. */
function regions(source: string): Map<string, string> {
  const found = new Map<string, string>();
  let open: [name: string, lines: string[]] | undefined;
  for (const line of source.split("\n")) {
    const start = /^\s*\/\/ #region (\S+)$/.exec(line);
    if (start?.[1] !== undefined) {
      if (open) {
        throw new Error(`region ${start[1]} begins inside ${open[0]}`);
      }
      open = [start[1], []];
    } else if (/^\s*\/\/ #endregion$/.test(line)) {
      if (!open) {
        throw new Error("a region ends that did not begin");
      }
      found.set(open[0], dedent(open[1]));
      open = undefined;
    } else {
      open?.[1].push(line);
    }
  }
  if (open) {
    throw new Error(`region ${open[0]} does not end`);
  }
  return found;
}

/** The blocks of TypeScript in a Markdown document, each with the line
 * it begins at. */
function blocks(markdown: string): [line: number, code: string][] {
  const found: [number, string][] = [];
  let open: [line: number, lines: string[]] | undefined;
  markdown.split("\n").forEach((line, index) => {
    if (open && line.trim() === "```") {
      found.push([open[0], open[1].join("\n").trim()]);
      open = undefined;
    } else if (open) {
      open[1].push(line);
    } else if (/^```(ts|typescript|tsx)\b/.test(line.trim())) {
      open = [index + 1, []];
    }
  });
  return found;
}

/** Every example, by its file and name. */
function examples(): Map<string, string> {
  const all = new Map<string, string>();
  for (const file of readdirSync(EXAMPLES).sort()) {
    const source = readFileSync(EXAMPLES + file, "utf8");
    for (const [name, code] of regions(source)) {
      all.set(`${file}#${name}`, code);
    }
  }
  return all;
}

test("regions are found, without their shared indentation", () => {
  const source = [
    "function f() {",
    "  // #region one",
    "  if (x) {",
    "    y();",
    "  }",
    "  // #endregion",
    "}",
    "// #region two",
    "z();",
    "// #endregion",
  ].join("\n");
  expect([...regions(source)]).toEqual([
    ["one", "if (x) {\n  y();\n}"],
    ["two", "z();"],
  ]);
  expect(() => regions("// #region open")).toThrow();
  expect(() => regions("// #endregion")).toThrow();
});

test("blocks of TypeScript are found in a document", () => {
  const markdown = "a\n```ts\nx();\n```\n```sh\nls\n```\n```ts\n\ny();\n```\n";
  expect(blocks(markdown)).toEqual([
    [2, "x();"],
    [8, "y();"],
  ]);
});

const all = examples();
const shown = new Set<string>();

for (const document of DOCUMENTS) {
  test(`every block of TypeScript in ${document} is an example`, () => {
    const found = blocks(readFileSync(ROOT + document, "utf8"));
    expect(found.length).toBeGreaterThan(0);
    for (const [line, code] of found) {
      const names = [...all].filter(([, example]) => example === code);
      for (const [name] of names) {
        shown.add(name);
      }
      if (names.length === 0) {
        throw new Error(
          `${document}:${line}: this block is no example in ts/test/docs:\n${code}`,
        );
      }
    }
  });
}

test("every example is shown in a document", () => {
  const unused = [...all.keys()].filter((name) => !shown.has(name));
  expect(unused).toEqual([]);
});
