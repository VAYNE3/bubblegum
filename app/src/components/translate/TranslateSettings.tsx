import React from "react";
import { useTranslation } from "react-i18next";
import type { TranslateEngine } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";
import { useTranslator } from "@/hooks/useTranslator";
import { Dropdown, SettingsGroup, ToggleSwitch } from "../ui";
import { SettingContainer } from "../ui/SettingContainer";
import { StylePicker } from "./StylePicker";
import { TranslatorRow } from "./TranslatorRow";

export const TranslateSettings: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting, isUpdating } = useSettings();
  const translator = useTranslator();
  const enabled = getSetting("translate_enabled") ?? true;
  const engine = getSetting("translate_engine") ?? "local";
  return (
    <>
      <SettingsGroup>
        <ToggleSwitch
          checked={enabled}
          onChange={(on) => updateSetting("translate_enabled", on)}
          isUpdating={isUpdating("translate_enabled")}
          label={t("translate.toggle.title")}
          description={t("translate.toggle.description")}
          descriptionMode="inline"
          grouped
        />
      </SettingsGroup>
      {enabled && (
        <>
          <SettingsGroup title={t("translate.style.title")}>
            <div className="px-5 py-4">
              <StylePicker />
            </div>
          </SettingsGroup>
          <SettingsGroup title={t("translate.engine.title")}>
            <SettingContainer
              title={t("translate.engine.where")}
              description={t(`translate.engine.${engine}Note`, {
                service:
                  translator?.online ?? t("translate.engine.yourService"),
              })}
              descriptionMode="inline"
              grouped
            >
              <Dropdown
                options={[
                  { value: "local", label: t("translate.engine.local") },
                  { value: "online", label: t("translate.engine.online") },
                ]}
                selectedValue={engine}
                onSelect={(value) =>
                  updateSetting("translate_engine", value as TranslateEngine)
                }
              />
            </SettingContainer>
            {engine === "local" && <TranslatorRow removable />}
            {engine === "online" && translator && !translator.online && (
              <p className="px-5 py-3 text-[13px] leading-[1.55] text-ink-2">
                {t("translate.engine.noService")}
              </p>
            )}
          </SettingsGroup>
        </>
      )}
    </>
  );
};
