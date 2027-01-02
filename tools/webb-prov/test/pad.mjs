// The gamepad in the web view (SPEC-7.2.9, SPEC-7.2.10, docs/webb/W6.md):
// the browser's own and the one drawn on a touch screen, as the rules in
// vy-webb.mjs have them, without a browser and without anything built. What
// a page is given of them is tried in granskning.mjs, with the core.
//
//   node tools/webb-prov/test/pad.mjs

import {
  PAD_BITS, padOf, padStick, padTriggers, padWatch, padLayout, padParts, signSize, touchPad, finePixels, ARMED_MS, STICK_REACH,
  idRules, FINGER_AWAY, YES_AFTER_MS, chordOf, keysToKeep, wholeWithLock,
} from '../web/vy-webb.mjs';
import { cardQueue } from '../web/vy-webb-gl.mjs';

const tests = [];
const test = (title, fn) => tests.push({ title, fn });
const assert = (ok, message) => {
  if (!ok) throw new Error(message);
};
const same = (a, b, what) => assert(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)}, not ${JSON.stringify(b)}`);
const x = (v) => (v << 16) >> 16;
const y = (v) => v >> 16;

/** A gamepad as the browser has it, with these buttons down. */
const gamepad = (down = [], axes = [0, 0, 0, 0], more = {}) => ({
  index: 0, connected: true, mapping: 'standard', axes,
  buttons: Array.from({ length: 17 }, (_, i) => ({ pressed: down.includes(i), value: down.includes(i) ? 1 : 0 })), ...more,
});

test('SPEC-L.33.1, SPEC-7.2.9: the browser\'s standard layout is the event\'s', () => {
  // The browser's numbers, 6 and 7 being the triggers, which are no buttons here.
  const bits = [0, 1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 13, 14, 15].map((i) => padOf(gamepad([i]))[0]);
  same(bits, Array.from({ length: 14 }, (_, i) => 1 << i), 'the fourteen buttons');
  same(padOf(gamepad([6, 7, 16])), [0, 0, 0, 32767 | (32767 << 16)], 'the triggers, and the button of the browser\'s own');
  const s = padOf(gamepad([], [1, 0, 0, -1]));
  same([x(s[1]), y(s[1]), x(s[2]), y(s[2])], [32767, 0, 0, -32767], 'the sticks, y down');
  assert(padOf(null) === null && padOf(gamepad([0], [], { mapping: '' })) === null
    && padOf(gamepad([0], [], { connected: false })) === null, 'one without the standard layout is read');
  // What a browser never says is no number either.
  same(padOf(gamepad([], [NaN, undefined, 5, -9]))[1], 0, 'a stick that says nothing');
  same(x(padOf(gamepad([], [0, 0, 5, 0]))[2]), 32767, 'a stick that says too much');
});

test('SPEC-11.3.14, SPEC-7.2.9: the rest and the steps are the client\'s', () => {
  assert(padStick(0.1, 0.1) === 0 && padStick(0.15, 0) === 0, 'a worn stick is told of');
  assert(padStick(0.16, 0) !== 0, 'no way out of the rest');
  assert(padTriggers(0.05, 0.04) === 0 && padTriggers(1, 0) === 32767, 'the triggers');
  const seen = new Set();
  for (let i = 0; i <= 5000; i++) seen.add(x(padStick(i / 5000, 0)));
  assert(seen.size === 128, `${seen.size} steps from rest to the end, not 128`);
  for (let a = 0; a < 6.28; a += 0.1) {
    const s = padStick(Math.cos(a), Math.sin(a));
    assert(Math.abs(Math.hypot(x(s), y(s)) - 32767) < 260, 'the end of the way is not a round');
  }
});

test('SPEC-L.33.2, SPEC-L.33.3, SPEC-L.33.4: whose the pad is, and from when', () => {
  const w = padWatch();
  const pad = (id, bits, stick = 0, more = {}) => ({ id, state: [bits, stick, 0, 0], ...more });
  // A button held since before the page's turn is no press.
  w.look([pad(0, 1)]);
  assert(w.next() === null, 'a button held since before');
  w.look([pad(0, 0, 77)]);
  assert(w.next() === null, 'a stick alone');
  w.look([pad(0, 2)]);
  same(w.next(), [2, 0, 0, 0], 'the first press');
  assert(w.next() === null, 'the page has it');
  w.look([pad(0, 0, 77)]);
  same(w.next(), [0, 77, 0, 0], 'and from then on the stick');
  // Pressed and let go between two frames: down in the first.
  w.look([pad(0, 4)]);
  w.look([pad(0, 0)]);
  same(w.next(), [4, 0, 0, 0], 'a short press');
  same(w.next(), [0, 0, 0, 0], 'and its end');
  // Another gamepad, whose button is pressed; the browser shows it only then.
  w.look([pad(0, 0, 55), pad(1, 8, 66)]);
  same(w.next(), [8, 66, 0, 0], 'the one last pressed');
  w.look([pad(0, 0, 55), pad(1, 0, 66)]);
  same(w.next(), [0, 66, 0, 0], 'still that one');
  w.look([pad(0, 0, 55)]);
  same(w.next(), [0, 0, 0, 0], 'gone: at rest');
  w.look([pad(0, 0, 56)]);
  assert(w.next() === null, 'the other one without a press');
  // The turn ends: at rest, and nothing before a new press.
  w.look([pad(0, 1, 56)]);
  w.next();
  w.rest();
  same(w.next(), [0, 0, 0, 0], 'the turn is over');
  w.look([pad(0, 1, 56)]);
  assert(w.next() === null, 'held since before the new turn');
  // The drawn one is the page's while a finger is on it.
  w.look([pad(0, 0), pad('drawn', 0, 99, { drawn: true })]);
  same(w.next(), [0, 99, 0, 0], 'the drawn one, without a button');
  assert(w.whose() === 'drawn', 'whose it is');
});

const SCREENS = [
  [844, 390, {}], [844, 390, { left: 47, right: 47, bottom: 21 }], [932, 430, {}], [915, 412, {}], [852, 340, {}],
  [740, 360, {}], [667, 375, {}], [640, 360, {}], [1180, 820, {}], [390, 844, {}], [360, 740, {}],
];

test('SPEC-7.2.10: the drawn buttons have room for a thumb, lie apart, inside the safe edges, and leave the middle free', () => {
  for (const [w, h, safe] of SCREENS) {
    const at = `${w}x${h} ${JSON.stringify(safe)}`;
    const { left = 0, right = 0, top = 0, bottom = 0 } = safe;
    const plan = padLayout(w, h, safe);
    const all = Object.entries(plan.buttons);
    same(all.map(([n]) => n).sort(), Object.keys(PAD_BITS).sort(), `${at}: the fourteen`);
    for (const [name, b] of all) {
      const most = ['A', 'B', 'X', 'Y'].includes(name) ? 48 : ['LB', 'RB'].includes(name) ? 42 : ['LEFT', 'RIGHT', 'DOWN', 'LS'].includes(name) ? 36 : 29;
      assert(2 * b.r >= most, `${at}: ${name} is ${2 * b.r} px`);
      assert(b.x - b.r >= left + 6 && b.x + b.r <= w - right - 6 && b.y - b.r >= top + 6 && b.y + b.r <= h - bottom - 6,
        `${at}: ${name} is not inside the safe edges`);
      for (const [other, o] of all) {
        if (other === name) continue;
        const gap = Math.hypot(b.x - o.x, b.y - o.y) - b.r - o.r;
        assert(gap >= 5, `${at}: ${name} and ${other} lie ${gap.toFixed(1)} px apart`);
      }
      if (w > h) {
        const middle = Math.abs(b.x - 0.5 * w) < 0.17 * w;
        assert(!middle, `${at}: ${name} is over the middle`);
      }
    }
    const { stick } = plan;
    assert(stick.x - stick.r >= left && stick.y + stick.r <= h - bottom, `${at}: the stick is off the screen`);
    if (w > h) assert(stick.x + stick.r < 0.33 * w, `${at}: the stick is over the middle`);
  }
});

const laid = (whole = true) => {
  const pad = touchPad();
  const plan = padLayout(844, 390);
  pad.lay(plan, whole);
  const press = (id, name, ms) => pad.down(id, plan.buttons[name].x + 3, plan.buttons[name].y - 3, ms);
  return { pad, plan, press };
};

test('SPEC-7.2.10: the stick stands where the thumb is laid, and comes along past its end', () => {
  const { pad, plan } = laid();
  assert(pad.down(1, 150, 250, 0) === 'stick', 'the left side is not the stick\'s');
  same(pad.take(1).state, [0, 0, 0, 0], 'laid down, not moved');
  pad.move(1, 150 + plan.stick.r, 250);
  same(x(pad.take(2).state[1]), 32767, 'to its end');
  pad.move(1, 350, 250);
  assert(Math.abs(pad.shows().stick.x - (350 - plan.stick.r)) < 0.01, 'it does not come along');
  pad.move(1, 350 - plan.stick.r, 250);
  same(pad.take(3).state[1], 0, 'and back from there is rest at once');
  // A second finger there does not take the stick.
  assert(pad.down(2, 120, 200, 4) === 'view', 'two sticks');
  pad.up(1, 5);
  assert(pad.shows().stick === null && pad.take(6).state[1] === 0, 'lifted, it is not at rest');
  assert(STICK_REACH >= 40, 'a stick shorter than a thumb turns');
});

test('SPEC-7.2.10: two thumbs at once, a button that turns the view too, and a tap', () => {
  const { pad, plan, press } = laid();
  pad.down(1, 100, 300, 0);
  pad.move(1, 100, 200);
  assert(press(2, 'LB', 10) === 'button', 'no button');
  let t = pad.take(11);
  assert(t.state[0] === PAD_BITS.LB && y(t.state[1]) === -32767 && t.touched, 'walking and guarding');
  const b = plan.buttons.LB;
  pad.move(2, b.x + 6, b.y);
  t = pad.take(12);
  assert(t.dx === 0 && t.dy === 0, 'a thumb that shakes turns the view');
  pad.move(2, b.x + 30, b.y);
  pad.move(2, b.x + 60, b.y + 5);
  t = pad.take(13);
  assert(t.dx === 30 && t.dy === 5 && t.state[0] === PAD_BITS.LB, 'drawn on from a button, the view does not turn');
  pad.up(2, 14);
  same(pad.take(15).state[0], 0, 'let go');
  // Where there is no button the thumb turns the view, and clicks when it only taps.
  assert(pad.down(3, 480, 120, 1000) === 'view', 'the right side does not turn the view');
  assert(pad.up(3, 1100) === 'tap', 'a tap is no click');
  pad.down(3, 480, 120, 2000);
  assert(pad.up(3, 2600) === null, 'a finger that rested there clicks');
  pad.down(3, 480, 120, 3000);
  for (let i = 1; i <= 10; i++) pad.move(3, 480 + 10 * i, 120);
  assert(pad.take(3050).dx >= 80, 'the view lags behind the finger');
  assert(pad.up(3, 3100) === null, 'a short pull clicks');
});

test('SPEC-7.2.10, SPEC-11.3.14: a tap between two frames is not lost', () => {
  const { pad, press } = laid();
  press(1, 'X', 0);
  pad.up(1, 5);
  const t = pad.take(6);
  assert(t.pressed === PAD_BITS.X && t.state[0] === 0 && t.touched, 'the tap is lost');
  const w = padWatch();
  w.look([{ id: 'drawn', state: t.state, pressed: t.pressed, drawn: t.touched }]);
  same(w.next(), [PAD_BITS.X, 0, 0, 0], 'the frame after it');
  same(w.next(), [0, 0, 0, 0], 'and the next');
});

test('SPEC-7.2.10: RB tapped goes down with the next button, for a while', () => {
  const { pad, press } = laid();
  const tap = (name, ms) => { press(1, name, ms); const t = pad.take(ms); pad.up(1, ms + 80); return t; };
  assert(tap('RB', 0).state[0] === PAD_BITS.RB, 'RB is a button too');
  assert(pad.take(100).state[0] === 0 && pad.shows().armed, 'it does not wait for the next');
  let t = tap('X', 900);
  same([t.state[0], t.pressed], [PAD_BITS.RB | PAD_BITS.X, PAD_BITS.RB | PAD_BITS.X], 'the next goes without it');
  same(tap('X', 1200).state[0], PAD_BITS.X, 'and the one after with it');
  tap('RB', 2000);
  tap('RB', 2300);
  same(tap('X', 2600).state[0], PAD_BITS.X, 'a second tap does not take it back');
  tap('RB', 3000);
  same(tap('Y', 3080 + ARMED_MS + 1).state[0], PAD_BITS.Y, 'it waits for ever');
  // Held, as on a gamepad, with another finger on the next: no tap.
  press(1, 'RB', 20_000);
  press(2, 'B', 20_050);
  same(pad.take(20_060).state[0], PAD_BITS.RB | PAD_BITS.B, 'held together');
  pad.up(2, 20_100);
  pad.up(1, 20_120);
  assert(!pad.shows().armed, 'held together, it waits for one more');
  // Put away, nothing is held.
  press(1, 'A', 21_000);
  pad.clear();
  same(pad.take(21_001), { state: [0, 0, 0, 0], pressed: 0, dx: 0, dy: 0, touched: false }, 'put away');
});

test('SPEC-7.2.10: RB that waits in vain is seen to wait no more', () => {
  const { pad, press } = laid();
  press(1, 'RB', 0);
  pad.up(1, 80);
  pad.take(80 + ARMED_MS);
  assert(pad.shows().armed, 'it waits too short');
  pad.take(81 + ARMED_MS);
  assert(!pad.shows().armed, 'it is drawn as waiting for ever');
  same((press(1, 'X', 82 + ARMED_MS), pad.take(83 + ARMED_MS).state[0]), PAD_BITS.X, 'and goes along');
});

test('SPEC-7.2.10: a finger the browser takes lets go, and is no tap', () => {
  const { pad, press } = laid();
  press(1, 'X', 0);
  pad.down(2, 100, 300, 0);
  pad.move(2, 100, 200);
  same(pad.take(1).state[0], PAD_BITS.X, 'down');
  pad.lost(1);
  const t = pad.take(2);
  assert(t.state[0] === 0 && y(t.state[1]) === -32767, 'the button is still down, or the stick went with it');
  pad.lost(2);
  same(pad.take(3).state, [0, 0, 0, 0], 'the stick');
  // Taken, RB waits for nothing, and a lift that comes after it is nothing.
  press(3, 'RB', 100);
  pad.lost(3);
  assert(pad.up(3, 110) === null && !pad.shows().armed, 'RB waits after it');
  pad.down(4, 480, 120, 200);
  pad.lost(4);
  assert(pad.up(4, 210) === null, 'a finger that was taken clicks');
});

test('SPEC-7.2.10: two fingers on one button, and it is down till both are lifted', () => {
  const { pad, press } = laid();
  press(1, 'X', 0);
  press(2, 'X', 5);
  same(pad.take(6).state[0], PAD_BITS.X, 'both');
  pad.up(1, 10);
  let t = pad.take(11);
  same([t.state[0], t.pressed], [PAD_BITS.X, 0], 'one lifted');
  pad.up(2, 20);
  t = pad.take(21);
  same([t.state[0], t.pressed], [0, 0], 'both lifted');
});

test('SPEC-7.2.10: a turn not yet given is forgotten when it is put away, and a button turns nothing without the lock', () => {
  const { pad } = laid();
  pad.down(1, 480, 120, 0);
  pad.move(1, 520, 120);
  pad.move(1, 560, 120);
  pad.clear();
  pad.move(1, 700, 120);
  same([pad.take(5).dx, pad.up(1, 6)], [0, null], 'put away');
  const free = laid(false);
  const b = free.plan.buttons.X;
  assert(free.pad.down(1, b.x, b.y, 0) === 'button', 'no button');
  for (let i = 1; i <= 8; i++) free.pad.move(1, b.x - 12 * i, b.y);
  const t = free.pad.take(1);
  same([t.dx, t.dy, t.state[0]], [0, 0, PAD_BITS.X], 'without the lock');
});

// Granskning 0204, fynd 2: a finger goes through the air, so that each press
// of the same place was a move, and a place a page had the user tap a yes.
test('SPEC-7.2.10, SPEC-11.3.8: a finger that keeps pressing where the question came says no yes', () => {
  const row = { left: 0, top: 0, right: 844, bottom: 44 };
  const asked = (fingers, at = 10_000) => {
    const q = idRules();
    for (const [px, py, ms] of fingers) q.finger(px, py, ms, py < 44);
    q.pressed(at - 100);
    assert(q.ask(at - 50, { visible: true, focused: true }), 'not asked');
    q.shown(at, { under: q.pressedIn(row, at) });
    return q;
  };
  let q = asked([[700, 20, 9900]]);
  assert(q.needsMove(), 'a finger just there is not seen');
  for (let i = 1; i <= 30; i++) q.finger(700 + (i % 7) * 4, 14 + (i % 5) * 4, 10_000 + 200 * i, true);
  assert(q.needsMove() && !q.yesCounts(20_000), 'the same place pressed again is a yes');
  q.finger(700 - FINGER_AWAY, 20, 20_000, true);
  assert(!q.needsMove() && q.yesCounts(20_000), 'a press well away from there is none');
  // Beside the row it is the same place still (fynd 14): the way over its edge and back.
  q = asked([[700, 42, 9900]]);
  for (const [i, py] of [41, 46, 34].entries()) q.finger(700, py, 10_800 + 800 * i, py < 44);
  assert(q.needsMove() && !q.yesCounts(13_200), 'a press just under the row opens for a yes');
  assert(asked([[700, 44 + FINGER_AWAY - 1, 9900]]).needsMove(), 'a press beside the row is forgotten');
  assert(!asked([[700, 44 + FINGER_AWAY, 9900]]).needsMove(), 'a press well away from it is not');
  // Outside the row: it is seen, and the question stands its time anew.
  q = asked([[700, 20, 9900]]);
  q.finger(700, 300, 12_000, false);
  assert(!q.needsMove() && !q.yesCounts(12_000 + YES_AFTER_MS - 1) && q.yesCounts(12_000 + YES_AFTER_MS), 'the time does not begin anew');
  // Two fingers in turn: the last one is on the page, and the one before it there.
  q = asked([[700, 20, 9000], [300, 300, 9900]]);
  assert(q.needsMove(), 'another finger beside it hides the first');
  // Two places in turn, the last of them far from Tillåt: the other is one
  // that was pressed too (fynd 14).
  q = asked([[700, 20, 8200], [300, 20, 9050], [700, 20, 9100], [300, 20, 9900]]);
  q.finger(704, 22, 11_000, true);
  assert(q.needsMove() && !q.yesCounts(11_000), 'the other of two places pressed in turn is a yes');
  q.finger(500, 22, 11_500, true);
  assert(q.yesCounts(11_500), 'a press away from both is none');
  // Long ago, or never in the row: nothing to wait for.
  assert(!asked([[700, 20, 6000], [300, 300, 9900]]).needsMove(), 'a press long ago');
  assert(!asked([[300, 300, 9900]]).needsMove(), 'a press on the page alone');
});

test('SPEC-7.2.10: without the lock only the stick\'s ring and the buttons are the gamepad\'s', () => {
  const { pad, plan, press } = laid(false);
  assert(pad.down(1, 480, 120, 0) === null && pad.down(1, 300, 200, 0) === null, 'the page\'s own finger is taken');
  assert(pad.down(1, plan.stick.x + 9, plan.stick.y, 0) === 'stick' && press(2, 'A', 0) === 'button', 'the gamepad\'s own is not');
});

test('a slow telephone draws fewer pixels, a hidden page none fewer', () => {
  const f = finePixels([9, 6, 3]);
  const run = (ms, n) => { let last = null; for (let i = 0; i < n; i++) last = f.took(ms) ?? last; return last; };
  assert(run(16, 1000) === null && run(900, 50) === null && f.pixels() === 9, 'a quick one, or one that was hidden');
  assert(run(50, 41) === null, 'one slow spell');
  assert(run(50, 40) === 6 && f.pixels() === 6, 'two in a row');
  assert(run(50, 81) === 3 && run(50, 400) === null && f.pixels() === 3, 'to the last step and no further');
});

/**
 * `n` pictures to a card that takes `card` ms for each, by a page that takes
 * `work`; `pairs`: it says of none that it is done before all are. When each
 * was begun and was done.
 */
async function drawn({ card, work, pairs = false, n = 200 }) {
  let now = 0;
  const begun = [];
  const done = [];
  const gl = {
    SYNC_STATUS: 1, SIGNALED: 2, UNSIGNALED: 3, flush() {}, deleteSync() {},
    fenceSync: () => done[done.push(Math.max(now, done.at(-1) ?? 0) + card) - 1],
    getSyncParameter: (s) => (now >= (pairs ? done.at(-1) : s) ? 2 : 3),
  };
  const queue = cardQueue(gl, () => now, (go) => { now += 4; go(); });
  let waits = 0;
  while (begun.length < n) {
    const at = now;
    begun.push(at);
    now += work;
    if (queue.drew(at)) {
      waits += 1;
      await queue.ready();
    }
    now = Math.max(now, at + 1000 / 60);
  }
  const steps = begun.slice(n / 2).map((b, i) => b - begun[n / 2 + i - 1]);
  return { waits, least: Math.min(...steps), most: Math.max(...steps), late: Math.max(...begun.slice(n / 2).map((b, i) => done[n / 2 + i] - b)) };
}

test('a card in time is never waited for, whatever the page takes', async () => {
  for (const work of [2, 8, 30]) same((await drawn({ card: 5, work })).waits, 0, `the page taking ${work} ms`);
});

test('a slow card: the page goes on evenly, and no more than two of its pictures are on the way', async () => {
  const slow = await drawn({ card: 40, work: 8 });
  assert(slow.least >= 36 && slow.most <= 44 && slow.late <= 84, `its own pace: ${JSON.stringify(slow)}`);
  const pairs = await drawn({ card: 40, work: 8, pairs: true });
  assert(pairs.least >= 28 && pairs.most <= 60 && pairs.late <= 84, `done two at a time: ${JSON.stringify(pairs)}`);
});

test('SPEC-7.2.10, SPEC-8.1.2: the page says which buttons there are and what stands on them', () => {
  const all = padParts(null);
  assert(all.only === null && all.signs.length === 14 && !all.noStick && !all.noLook, 'a page that says nothing has less than all of it');
  same(all.signs.slice(0, 7), [['A', 'A'], ['B', 'B'], ['X', 'X'], ['Y', 'Y'], ['LB', 'LB'], ['RB', 'RB'], ['SELECT', 'Välj']], 'their own signs');
  const some = padParts({ buttons: { X: 'Slå', A: 'Hoppa', START: '', LEFT: ' ', B: 'Mycket längre än så' }, no_look: true });
  same(some.signs, [['A', 'Hoppa'], ['B', 'Mycket län'], ['X', 'Slå'], ['START', 'Meny'], ['LEFT', '←']], 'the page\'s own, in the event\'s order');
  same([some.only, some.noStick, some.noLook], [['A', 'B', 'X', 'START', 'LEFT'], false, true], 'what is left');
  // Each stands where it always does, and the place of one that is not there is the view's.
  const whole = padLayout(844, 390);
  const few = padLayout(844, 390, {}, some.only);
  same(Object.keys(few.buttons).sort(), ['A', 'B', 'LEFT', 'START', 'X'], 'the buttons laid');
  for (const [name, b] of Object.entries(few.buttons)) same(b, whole.buttons[name], name);
  const at = whole.buttons.Y;
  const t = touchPad(some);
  t.lay(few);
  assert(t.down(1, at.x, at.y, 0) === 'view', 'a button that is not drawn is pressed');
  t.move(1, at.x - 90, at.y, 0);
  t.move(1, at.x - 150, at.y, 0);
  same([t.take(1).state[0], t.take(1).dx], [0, 0], 'a view the page has none of is turned');
  assert(t.down(2, whole.stick.x, whole.stick.y, 0) === 'stick', 'no stick');
  const still = touchPad(padParts({ no_stick: true }));
  still.lay(padLayout(844, 390, {}, []));
  assert(still.down(1, whole.stick.x, whole.stick.y, 0) === 'view', 'a stick that is not there');
  // A word fits its button, and one letter is as big as before.
  assert(signSize('A', 28) === 0.78 * 28 && signSize('Hoppa', 28) * 5 * 0.58 <= 56 && signSize('Mycket län', 17) === 9, 'the size of a sign');
});

let failed = 0;
test('SPEC-A.2.2: a second mouse button is pressed and let go though the browser says it of a move', () => {
  // Right down, left down, right up, left up, as Chrome gives them.
  const as = [[2, 2], [0, 3], [2, 1], [0, 0]].map(([button, buttons]) => chordOf({ button, buttons }));
  same(as, ['down', 'down', 'up', 'up'], 'right, left, right, left');
  same(chordOf({ button: 1, buttons: 5 }), 'down', 'the wheel pressed under the left');
  same([chordOf({ button: -1, buttons: 3 }), chordOf({ button: 9, buttons: 3 })], [null, null], 'a move, and a button no page is given');
});

test('SPEC-7.2.15: on the whole screen Escape and Ctrl+W are the web view\'s, and never the way to another window', () => {
  same(keysToKeep({ whole: false }), null, 'in a window');
  same(keysToKeep({ whole: true, asking: true }), ['Escape'], 'while the row asks, the chords are the browser\'s');
  const all = keysToKeep({ whole: true });
  assert(all.includes('Escape') && all.includes('KeyW'), `with the mouse locked or not: ${all}`);
  assert(!all.some((k) => /Tab|Meta|OS|Alt|F\d/.test(k)), `the system's own ways stay: ${all}`);
});

test('SPEC-7.2.15: a page takes the whole screen on a press, where that gives it Ctrl+W', () => {
  const chrome = { may: true, lends: true, whole: false, own: true, left: false, locked: true, f11: false };
  same(wholeWithLock(chrome), true, 'a game of the site\'s with the mouse, in a browser that lends its keys');
  same(wholeWithLock({ ...chrome, locked: false }), false, 'without the mouse');
  same(wholeWithLock({ ...chrome, whole: true }), false, 'there already');
  same(wholeWithLock({ ...chrome, left: true }), false, 'the user has left it');
  same(wholeWithLock({ ...chrome, lends: false }), false, 'a browser that keeps its keys');
  same(wholeWithLock({ ...chrome, may: false }), false, 'a browser with no whole screen for a page');
  same(wholeWithLock({ ...chrome, own: false }), false, 'a page of somebody\'s account');
  same(wholeWithLock({ ...chrome, own: false, locked: false, f11: true }), true, 'any page, where the user is on the whole screen by F11');
  same(wholeWithLock({ ...chrome, f11: true, left: true }), false, 'and has left it there');
});

for (const { title, fn } of tests) {
  try {
    await fn();
    console.log(`ok   ${title}`);
  } catch (e) {
    failed += 1;
    console.log(`FAIL ${title}\n     ${e.message}`);
  }
}
console.log(`${tests.length - failed} of ${tests.length} hold`);
process.exit(failed ? 1 : 0);
