/** `- [ ] call them`, in its three parts. */
export const TASK = /^(\s*[-*+]\s+\[)([ xX])(\]\s+)/;

/** Ticks or unticks the task on a line of Markdown. */
export const toggleTask = (markdown: string, line: number): string =>
  markdown
    .split("\n")
    .map((text, i) =>
      i === line
        ? text.replace(
            TASK,
            (_, before: string, mark: string, after: string) =>
              `${before}${mark === " " ? "x" : " "}${after}`,
          )
        : text,
    )
    .join("\n");
