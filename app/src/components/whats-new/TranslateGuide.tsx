import React from "react";
import { useTranslation } from "react-i18next";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { Keycaps } from "../shared/Keycaps";
import { StylePicker } from "../translate/StylePicker";
import { TranslatorRow } from "../translate/TranslatorRow";

/** How to use Translate, with what it needs right there. */
export const TranslateGuide: React.FC = () => {
  const { t } = useTranslation();
  const osType = useOsType();
  const { getSetting } = useSettings();
  const shortcut = getSetting("bindings")?.transcribe?.current_binding ?? "";
  return (
    <div className="flex flex-col gap-4">
      <ol className="grid grid-cols-3 gap-2">
        {(["talk", "space", "read"] as const).map((step) => (
          <li
            key={step}
            className="flex flex-col gap-3 rounded-[16px] bg-wash p-3 text-[13px] leading-[1.5]"
          >
            <span className="flex h-7 items-center">
              {step === "talk" && shortcut && (
                <Keycaps binding={shortcut} osType={osType} />
              )}
              {step === "space" && <Keycaps binding="space" osType={osType} />}
              {step === "read" && (
                <span dir="ltr" className="font-medium">
                  {t("translate.guide.result")}
                </span>
              )}
            </span>
            {t(`translate.guide.${step}`)}
          </li>
        ))}
      </ol>
      <StylePicker />
      <div className="-mx-1 rounded-[16px] border border-line">
        <TranslatorRow />
      </div>
    </div>
  );
};
