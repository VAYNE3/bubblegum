import React from "react";
import { TASK } from "./tasks";

/** `**bold**` and `code`; everything else is plain text. */
const inline = (text: string) =>
  text
    .split(/(\*\*[^*]+\*\*|`[^`]+`)/)
    .map((part, i) =>
      part.startsWith("**") && part.length > 4 ? (
        <b key={i}>{part.slice(2, -2)}</b>
      ) : part.startsWith("`") && part.length > 2 ? (
        <code key={i}>{part.slice(1, -1)}</code>
      ) : (
        part
      ),
    );

/**
 * A summary's Markdown, line by line, so each line takes its own direction
 * and a task knows which line to tick.
 */
export const SummaryText: React.FC<{
  markdown: string;
  onToggle: (line: number) => void;
}> = ({ markdown, onToggle }) => (
  <div className="gum-summary">
    {markdown.split("\n").map((line, i) => {
      if (!line.trim()) return null;
      const heading = /^#{1,6}\s+(.*)/.exec(line);
      if (heading)
        return (
          <h3 key={i} dir="auto">
            {inline(heading[1])}
          </h3>
        );
      const task = TASK.exec(line);
      if (task)
        return (
          <label key={i} dir="auto">
            <input
              type="checkbox"
              checked={task[2] !== " "}
              onChange={() => onToggle(i)}
            />
            <span>{inline(line.slice(task[0].length))}</span>
          </label>
        );
      const bullet = /^\s*(?:[-*+]|\d+[.)])\s+(.*)/.exec(line);
      return (
        <p key={i} dir="auto" data-bullet={bullet ? "" : undefined}>
          {inline(bullet ? bullet[1] : line)}
        </p>
      );
    })}
  </div>
);
