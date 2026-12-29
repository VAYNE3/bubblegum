import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { getVersion } from "@tauri-apps/api/app";
import { openUrl } from "@tauri-apps/plugin-opener";
import { commands } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useUpdate } from "@/hooks/useUpdate";
import { UpdateChecksToggle } from "../settings/UpdateChecksToggle";
import { Button } from "../ui/Button";
import { SettingContainer } from "../ui/SettingContainer";
import { SettingsGroup } from "../ui/SettingsGroup";

export const UpdateSettings: React.FC = () => {
  const { t } = useTranslation();
  const { updateChecksLocked } = useSettings();
  const status = useUpdate();
  const [version, setVersion] = useState("");
  const [failed, setFailed] = useState<string | null>(null);

  useEffect(() => {
    void getVersion().then(setVersion);
  }, []);

  const busy = status.state === "checking" || status.state === "downloading";
  const act = async () => {
    setFailed(null);
    if (status.state === "manual") return openUrl(status.url);
    const result =
      status.state === "ready"
        ? await commands.installUpdate()
        : await commands.checkForUpdates();
    if (result.status === "error") setFailed(result.error);
  };

  return (
    <SettingsGroup title={t("updates.title")}>
      <SettingContainer
        title={t("updates.version", { version })}
        description={
          failed ?? t(`updates.status.${status.state}`, { ...status })
        }
        descriptionMode="inline"
        grouped={true}
      >
        <Button
          variant={
            status.state === "ready" || status.state === "manual"
              ? "primary"
              : "secondary"
          }
          disabled={busy || updateChecksLocked !== false}
          onClick={() => void act()}
        >
          {t(
            status.state === "ready"
              ? "updates.restart"
              : status.state === "manual"
                ? "updates.download"
                : "updates.check",
          )}
        </Button>
      </SettingContainer>
      <UpdateChecksToggle descriptionMode="inline" grouped={true} />
    </SettingsGroup>
  );
};
