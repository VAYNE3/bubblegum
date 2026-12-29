import type { UsageDay } from "@/bindings";

/** Words a minute most people type. */
export const TYPING_WPM = 40;

const DAYS = 28;

const dayKey = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

/** What Home shows about the days something was dictated. */
export const summarize = (usage: UsageDay[], now = new Date()) => {
  const words = new Map(usage.map((d) => [d.day, d.words]));
  const back = (n: number) =>
    words.get(
      dayKey(new Date(now.getFullYear(), now.getMonth(), now.getDate() - n)),
    ) ?? 0;
  const total = usage.reduce((sum, d) => sum + d.words, 0);
  const minutes = usage.reduce((sum, d) => sum + d.seconds, 0) / 60;

  // A streak isn't broken until a whole day is missed.
  let streak = 0;
  for (let n = back(0) ? 0 : 1; back(n); n++) streak++;

  return {
    today: back(0),
    total,
    pace: minutes ? Math.round(total / minutes) : 0,
    saved: Math.max(0, Math.round(total / TYPING_WPM - minutes)),
    streak,
    days: Array.from({ length: DAYS }, (_, i) => back(DAYS - 1 - i)),
  };
};
