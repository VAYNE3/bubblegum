import React from "react";
import { useTranslation } from "react-i18next";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { CustomWords } from "../CustomWords";
import { Snippets } from "./Snippets";

export const DictionarySettings: React.FC = () => {
  const { t } = useTranslation();
  return (
    <div className="max-w-3xl w-full mx-auto space-y-6">
      <SettingsGroup title={t("sidebar.dictionary")}>
        <CustomWords descriptionMode="inline" grouped />
      </SettingsGroup>
      <SettingsGroup
        title={t("snippets.title")}
        description={t("snippets.description")}
      >
        <Snippets />
      </SettingsGroup>
    </div>
  );
};
