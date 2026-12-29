import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { X } from "lucide-react";
import type { Snippet } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { isComposingKeyEvent } from "@/lib/utils/keyboard";
import { notify } from "@/stores/noticeStore";
import { Button } from "../../ui/Button";
import { Input } from "../../ui/Input";

/** Short phrases that are typed out as something longer. */
export const Snippets: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const [trigger, setTrigger] = useState("");
  const [text, setText] = useState("");
  const snippets = getSetting("snippets") ?? [];
  const busy = isUpdating("snippets");
  const said = trigger.replace(/\s+/g, " ").trim();
  const ready = said !== "" && text.trim() !== "" && !busy;

  const add = () => {
    if (!ready) return;
    const same = (s: Snippet) => s.trigger.toLowerCase() === said.toLowerCase();
    if (snippets.some(same)) {
      notify({ title: t("snippets.duplicate", { trigger: said }) });
      return;
    }
    updateSetting("snippets", [{ trigger: said, text }, ...snippets]);
    setTrigger("");
    setText("");
  };

  const addOnEnter = (e: React.KeyboardEvent) => {
    if (e.key !== "Enter" || isComposingKeyEvent(e.nativeEvent)) return;
    e.preventDefault();
    add();
  };

  const shown = (s: Snippet) =>
    s.text === "\n"
      ? t("snippets.lineBreak")
      : s.text === "\n\n"
        ? t("snippets.paragraph")
        : s.text;

  return (
    <>
      <div className="flex items-center gap-[6px] p-[10px]">
        <Input
          dir="auto"
          className="w-[32%]"
          value={trigger}
          maxLength={60}
          onChange={(e) => setTrigger(e.target.value)}
          onKeyDown={addOnEnter}
          placeholder={t("snippets.trigger")}
          aria-label={t("snippets.trigger")}
        />
        <Input
          dir="auto"
          className="min-w-0 flex-1"
          value={text}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={addOnEnter}
          placeholder={t("snippets.text")}
          aria-label={t("snippets.text")}
        />
        <Button onClick={add} disabled={!ready} size="lg">
          {t("snippets.add")}
        </Button>
      </div>
      {snippets.length === 0 && (
        <p className="px-5 py-4 text-sm text-ink-2">{t("snippets.empty")}</p>
      )}
      {snippets.map((s) => (
        <div key={s.trigger} className="flex items-center gap-3 px-5 py-2">
          <span dir="auto" className="w-[32%] truncate text-sm font-medium">
            {s.trigger}
          </span>
          <span
            dir="auto"
            className="min-w-0 flex-1 truncate text-sm text-ink-2"
          >
            {shown(s)}
          </span>
          <button
            type="button"
            className="gum-round"
            disabled={busy}
            aria-label={t("snippets.remove", { trigger: s.trigger })}
            title={t("snippets.remove", { trigger: s.trigger })}
            onClick={() =>
              updateSetting(
                "snippets",
                snippets.filter((x) => x.trigger !== s.trigger),
              )
            }
          >
            <X size={16} strokeWidth={1.6} />
          </button>
        </div>
      ))}
    </>
  );
};
