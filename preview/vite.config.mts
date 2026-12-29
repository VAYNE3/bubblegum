import { readFileSync } from "node:fs";
import { mergeConfig } from "vite";
import base from "../app/vite.config";
export default async () =>
  mergeConfig(await (base as any)({}), {
    root: new URL("../app", import.meta.url).pathname,
    plugins: [{ name: "mock", transformIndexHtml: { order: "pre", handler: () => [{ tag: "script", children: ["notes.mock.js", "mock.js"].map((f) => readFileSync(new URL(f, import.meta.url), "utf8")).join("\n"), injectTo: "head-prepend" }] } }],
  });
