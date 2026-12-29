/** `1:02:09`, or `2:09` in the first hour. */
export const clock = (ms: number): string => {
  const s = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, "0");
  const minutes = Math.floor(s / 60);
  return minutes < 60
    ? `${minutes}:${two(s % 60)}`
    : `${Math.floor(minutes / 60)}:${two(minutes % 60)}:${two(s % 60)}`;
};

/** Just the time today, the weekday this week, and the date before that. */
export const when = (ms: number, language: string, now = Date.now()) => {
  const date = new Date(ms);
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  const days = (midnight - new Date(ms).setHours(0, 0, 0, 0)) / 864e5;
  if (days < 1)
    return date.toLocaleTimeString(language, {
      hour: "numeric",
      minute: "2-digit",
    });
  if (days < 7) return date.toLocaleDateString(language, { weekday: "long" });
  return date.toLocaleDateString(language, {
    day: "numeric",
    month: "short",
    year: "numeric",
  });
};
