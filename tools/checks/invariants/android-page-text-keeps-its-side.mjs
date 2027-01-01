import assert from "node:assert/strict";
import { test } from "node:test";
import { files, read, withoutComments } from "../../../scripts/lib/gpui-source.mjs";

const READING = "apps/android/app/src/main/kotlin/com/ardia/android/reading";
const PAGE_TEXT = /(?<![\w.])(?:(?:session|content|block)\.(?:title|query|text|answer)|title|query|paragraph)\b(?!\s*=)/g;

const closing = (code, open) => {
  const pair = code[open] === "(" ? "()" : "{}";
  for (let at = open, depth = 0; at < code.length; at++) {
    if (code[at] === pair[0]) depth++;
    else if (code[at] === pair[1] && --depth === 0) return at;
  }
  return code.length;
};

const calls = (code, name) => [...code.matchAll(new RegExp(`(?<![\\w.])${name}\\s*\\(`, "g"))].map((match) => {
  const open = match.index + match[0].length - 1;
  const end = closing(code, open);
  return { start: match.index, end, given: code.slice(open + 1, end) };
});

const shownPageText = (source) => {
  const code = withoutComments(source, "page.kt").replace(/"(?:\\.|[^"\\\n])*"/g, (text) => " ".repeat(text.length));
  const wrappers = calls(code, "InReadingDirection").flatMap(({ start, end, given }) => {
    const block = code.slice(end + 1).match(/^\s*\{/);
    return block ? [{ start, end: closing(code, end + block[0].length), given }] : [];
  });
  return calls(code, "Text").flatMap(({ start, given }) => {
    const words = [...given.matchAll(PAGE_TEXT)].map(([word]) => word);
    const nearest = wrappers.filter((wrapper) => wrapper.start < start && start < wrapper.end).at(-1);
    return words.slice(0, 1).map((word) => ({ word, kept: nearest?.given.trim() === word }));
  });
};

test("text from a page or a question keeps its own side on Android (#20055)", () => {
  const shown = files(READING, (path) => path.endsWith(".kt")).flatMap((path) => shownPageText(read(path)).map((text) => ({ path, ...text })));
  assert.ok(shown.length >= 7, `only ${shown.length} were found`);
  assert.deepEqual(shown.filter(({ kept }) => !kept).map(({ path, word }) => `${path}: ${word}`), [], "wrap the Text in InReadingDirection(that same text), or Hebrew and Arabic start on the left");
});

test("the check rejects page text on the phone's side", () => {
  const kept = (code) => shownPageText(code).map((text) => text.kept);
  assert.deepEqual(kept("for (paragraph in content.paragraphs) { Text(paragraph, style = body) }"), [false]);
  assert.deepEqual(kept('Text(content.title.ifBlank { fallback }, color = ink)'), [false]);
  assert.deepEqual(kept("Text(session.query, style = headline)"), [false]);
  assert.deepEqual(kept("Text(citedText(block.text, primary, onCite), style = body)"), [false]);
  assert.deepEqual(kept("InReadingDirection(content.paragraphs + title) { Text(paragraph) }"), [false]);
  assert.deepEqual(kept("InReadingDirection(title) { Text(title) }\nText(paragraph)"), [true, false]);
  assert.deepEqual(kept("InReadingDirection(content.paragraphs + title) { InReadingDirection(paragraph) { Text(paragraph) } }"), [true]);
  assert.deepEqual(kept('AlertDialog(title = { Text("Remove?") }, text = { Text(message) })'), []);
});
