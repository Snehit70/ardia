import assert from "node:assert/strict";
import { test } from "node:test";
import { production, quoted, read, rust } from "../../../scripts/lib/gpui-source.mjs";

test("every event a program can subscribe to is sent somewhere (#12437)", () => {
  const home = "crates/app/src/control_events.rs";
  const lists = /const (?:EVENTS|NAMED_ONLY): &\[&str\] = &\[[\s\S]*?\];/g;
  const [advertised] = read(home).match(lists);
  const names = quoted(advertised);
  assert.ok(names.length > 30, "the list of events was found");
  const asks = /\b(?:wants|wanted|contains|matches!)\([^)]*\)/g;
  const sent = new Set(rust("crates/app/src").filter((path) => !path.endsWith("/regressions.rs")).flatMap((path) => quoted(production(read(path)).replace(lists, "").replace(asks, ""))));
  assert.deepEqual(names.filter((name) => !sent.has(name)), []);
});
