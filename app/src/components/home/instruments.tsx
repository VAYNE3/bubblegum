import React from "react";

// 5x7 dot glyphs, a row per number (bits left to right).
const GLYPHS: Record<string, number[]> = {
  "0": [14, 17, 17, 17, 17, 17, 14],
  "1": [4, 12, 4, 4, 4, 4, 14],
  "2": [14, 17, 1, 6, 8, 16, 31],
  "3": [30, 1, 1, 14, 1, 1, 30],
  "4": [2, 6, 10, 18, 31, 2, 2],
  "5": [31, 16, 30, 1, 1, 17, 14],
  "6": [14, 16, 16, 30, 17, 17, 14],
  "7": [31, 1, 2, 2, 4, 4, 4],
  "8": [14, 17, 17, 14, 17, 17, 14],
  "9": [14, 17, 17, 15, 1, 1, 14],
};

/** A number in dots. Anything but digits is set in light type. */
export const DotNumber: React.FC<{ value: string; size?: number }> = ({
  value,
  size = 5,
}) => {
  const drawable = [...value].every((c) => GLYPHS[c]);
  if (!drawable)
    return (
      <span className="gum-number" style={{ fontSize: size * 9.4 }}>
        {value}
      </span>
    );
  let x = 0;
  const dots: React.ReactNode[] = [];
  [...value].forEach((char, i) => {
    const glyph = GLYPHS[char];
    glyph.forEach((row, y) => {
      for (let c = 0; c < 5; c++)
        if (row & (16 >> c))
          dots.push(
            <circle
              key={`${i}-${y}-${c}`}
              cx={x + c + 0.5}
              cy={y + 0.5}
              r={0.4}
            />,
          );
    });
    x += 6;
  });
  const width = x - 1;
  return (
    <svg
      role="img"
      aria-label={value}
      viewBox={`0 0 ${width} 7`}
      style={{ width: width * size, height: 7 * size }}
      className="block max-w-full fill-current"
    >
      {dots}
    </svg>
  );
};

/** A tick ruler with one tall mark at the value and a small one at `note`. */
export const Ruler: React.FC<{ value: number; note: number; max: number }> = ({
  value,
  note,
  max,
}) => {
  const ticks = 41;
  const at = (n: number) => Math.round((Math.min(n, max) / max) * (ticks - 1));
  return (
    <svg
      viewBox="0 0 164 26"
      preserveAspectRatio="none"
      aria-hidden="true"
      className="gum-ruler"
    >
      {Array.from({ length: ticks }, (_, i) => {
        const here = value > 0 && i === at(value);
        const mark = i === at(note);
        return (
          <line
            key={i}
            x1={2 + i * 4}
            x2={2 + i * 4}
            y1={here ? 0 : mark ? 8 : 15}
            y2={26}
            data-at={here || undefined}
            data-note={mark || undefined}
          />
        );
      })}
    </svg>
  );
};

/** A column of dots for each day, today last. */
export const DotDays: React.FC<{ days: number[]; label: string }> = ({
  days,
  label,
}) => {
  const rows = 7;
  const top = Math.max(...days, 1);
  return (
    <svg
      role="img"
      aria-label={label}
      viewBox={`0 0 ${days.length * 10} ${rows * 10}`}
      className="gum-days"
    >
      {days.flatMap((words, day) => {
        const lit = words && Math.max(1, Math.round((words / top) * rows));
        return Array.from({ length: rows }, (_, row) => (
          <circle
            key={`${day}-${row}`}
            cx={day * 10 + 5}
            cy={(rows - row) * 10 - 5}
            r={row < lit ? 3.7 : 1.3}
            data-lit={row < lit || undefined}
            data-today={day === days.length - 1 || undefined}
          />
        ));
      })}
    </svg>
  );
};
