import React from "react";
import { Trans, useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { Keycaps } from "../../shared/Keycaps";
import { StylePicker } from "../../translate/StylePicker";
import { TranslatorRow } from "../../translate/TranslatorRow";
import { Button } from "../../ui/Button";
import { OnboardingShell, ScreenHeader, ScreenMain } from "../OnboardingShell";

interface TranslateProps {
  progress: { index: number; count: number };
  onBack: () => void;
  onContinue: () => void;
}

/** For people who speak Persian: English with one more key, in their style. */
export const Translate: React.FC<TranslateProps> = ({
  progress,
  onBack,
  onContinue,
}) => {
  const { t } = useTranslation();
  const osType = useOsType();
  return (
    <OnboardingShell
      progress={progress}
      onBack={onBack}
      hint={t("onboarding.translate.hint")}
      primary={
        <Button variant="primary" size="lg" onClick={onContinue}>
          {t("onboarding.shell.continue")}
        </Button>
      }
    >
      <ScreenMain
        header={
          <ScreenHeader
            title={t("onboarding.translate.title")}
            sub={
              <Trans
                i18nKey="onboarding.translate.subtitle"
                components={{
                  key: <Keycaps binding="space" osType={osType} />,
                }}
              />
            }
          />
        }
      >
        <div className="flex w-full flex-col gap-4 text-start">
          <StylePicker />
          <div className="rounded-panel border border-line-strong">
            <TranslatorRow />
          </div>
        </div>
      </ScreenMain>
    </OnboardingShell>
  );
};
