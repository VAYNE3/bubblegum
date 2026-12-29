import React from "react";
import { useTranslation } from "react-i18next";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { useUpdate } from "@/hooks/useUpdate";

/** In the footer, once a new version is waiting. */
export const UpdateChip: React.FC = () => {
  const { t } = useTranslation();
  const status = useUpdate();
  if (status.state !== "ready" && status.state !== "manual") return null;
  return (
    <button
      type="button"
      className="font-medium text-text underline underline-offset-2 cursor-pointer"
      onClick={() =>
        void (status.state === "manual"
          ? openUrl(status.url)
          : commands.installUpdate())
      }
    >
      {t(`updates.chip.${status.state}`, { version: status.version })}
    </button>
  );
};
