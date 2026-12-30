import React from "react";
import { useTranslation } from "react-i18next";
import { commands } from "@/bindings";
import { useTranslator } from "@/hooks/useTranslator";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";

/** The translator on this computer: get it, follow it, remove it. */
export const TranslatorRow: React.FC<{ removable?: boolean }> = ({
  removable = false,
}) => {
  const { t } = useTranslation();
  const local = useTranslator()?.local;
  if (!local) return null;
  const size =
    "megabytes" in local ? (local.megabytes / 1000).toFixed(1) : undefined;
  return (
    <SettingContainer
      title={t("translate.local.title")}
      description={t(`translate.local.${local.state}`, {
        size,
        percent: local.state === "downloading" ? local.percent : 0,
      })}
      descriptionMode="inline"
      grouped
    >
      {local.state === "downloading" ? (
        <Button
          variant="secondary"
          size="md"
          onClick={() => void commands.cancelTranslatorDownload()}
        >
          {t("translate.local.pause")}
        </Button>
      ) : local.state === "ready" ? (
        removable && (
          <Button
            variant="secondary"
            size="md"
            onClick={() => void commands.removeTranslator()}
          >
            {t("translate.local.remove")}
          </Button>
        )
      ) : (
        local.state !== "unsupported" && (
          <Button
            variant="primary"
            size="md"
            onClick={() => void commands.downloadTranslator()}
          >
            {t(
              local.state === "failed"
                ? "translate.local.retry"
                : "translate.local.get",
            )}
          </Button>
        )
      )}
    </SettingContainer>
  );
};
