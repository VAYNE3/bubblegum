// Standalone assert check (no JS unit-test runner in this repo). Run with:
//   bun src/components/home/usage.test.ts
import assert from "node:assert";
import { summarize } from "./usage";

const day = (day: string, words: number, seconds = words / 2) => ({
  day,
  words,
  seconds,
  dictations: 1,
});
const now = new Date(2026, 2, 1, 9);

const none = summarize([], now);
assert.deepEqual(
  [none.today, none.total, none.pace, none.saved, none.streak],
  [0, 0, 0, 0, 0],
);

const today = summarize([day("2026-03-01", 1200)], now);
assert.deepEqual(
  [today.today, today.pace, today.saved, today.streak, today.days[27]],
  [1200, 120, 20, 1, 1200],
);

// A streak crosses months, and isn't lost before today's first dictation.
const streak = summarize(
  [day("2026-02-25", 9), day("2026-02-27", 5), day("2026-02-28", 5)],
  now,
);
assert.deepEqual([streak.streak, streak.today], [2, 0]);

console.log("usage: all assertions passed");
