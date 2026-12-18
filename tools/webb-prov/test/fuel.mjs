// W0, question 1, in Node: every conformance case of the pages W0 runs,
// with the page's module rewritten to count fuel and the client's rules
// for the imports (tools/webb-prov). The frames' fuel must be the client's
// to the unit, as `vy-cli conformance --stats` prints it, and the image
// the golden one. Each page runs in a Worker, as the web view runs it.
//
//   node tools/webb-prov/test/fuel.mjs [module...]    (hello text dashboard)

import { readFileSync } from 'node:fs';
import { runCase, physical, openWorkerPage } from '../web/vy-webb.mjs';
import {
  cases, clientStats, summary, golden, differing, needBuilt, coreWasm, pageWasm, skippedCases, skippedLine,
} from './common.mjs';

const modules = process.argv.length > 2 ? process.argv.slice(2) : ['hello', 'text', 'dashboard'];
needBuilt(modules);
const list = cases(modules);
// The cases W0 cannot run are said, not skipped in silence (granskning 0128).
console.log(`${modules.join(', ')}: ${list.length} cases; ${skippedLine(skippedCases(modules))}`);
const client = clientStats(list.map((c) => c.name));
const core = await WebAssembly.compile(readFileSync(coreWasm));

let failed = 0;
const pad = (s, n) => String(s).padEnd(n);
console.log(`${pad('case', 28)}${pad('frames', 8)}${pad('costliest (frame)', 22)}${pad('last', 10)}${pad('client', 30)}image`);
for (const kase of list) {
  // In a Worker, as the web view runs a page (W1 punkt 7).
  const r = await runCase(core, readFileSync(pageWasm(kase.module)), kase, openWorkerPage);
  const mine = summary(r.frames.map(Number));
  const theirs = client[kase.name];
  const [w, h] = physical(kase.width, kase.height, kase.scale);
  const px = await r.page.render(w, h, kase.scale);
  r.page.close();
  const g = golden(kase.name);
  const diff = g.width === w && g.height === h ? differing(px, g) : w * h;
  const same = theirs && mine.frames === theirs.frames && mine.costliest === theirs.costliest
    && mine.costliestFrame === theirs.costliestFrame && mine.last === theirs.last;
  const ok = same && diff <= 0.001 * w * h;
  if (!ok) failed++;
  console.log(
    `${pad(kase.name, 28)}${pad(mine.frames, 8)}${pad(`${mine.costliest} (${mine.costliestFrame})`, 22)}${pad(mine.last, 10)}`
    + `${pad(theirs ? `${theirs.frames} ${theirs.costliest} (${theirs.costliestFrame}) ${theirs.last}` : 'none', 30)}`
    + `${diff} px differ${ok ? '' : '  FAIL'}`,
  );
}
console.log(`${list.length - failed} of ${list.length} cases: the client's fuel to the unit and its image; ${skippedCases(modules).length} skipped (above)`);
process.exit(failed ? 1 : 0);
