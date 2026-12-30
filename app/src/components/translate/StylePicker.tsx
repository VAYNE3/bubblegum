import React from "react";
import { useTranslation } from "react-i18next";
import type { TranslateStyle } from "@/bindings";
import { useSettings } from "@/hooks/useSettings";

const STYLES: TranslateStyle[] = [
  "gen_z",
  "casual",
  "friendly",
  "professional",
  "direct",
];

/** Said in Persian, whatever language the menus are in. */
const SAID =
  "سلام، ببین من امروز خیلی خسته‌ام، می‌شه جلسه رو بندازیم فردا ساعت پنج؟";

/** How translations should sound, shown on one real sentence. */
export const StylePicker: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const style = getSetting("translate_style") ?? "casual";
  return (
    <div className="flex flex-col gap-3 text-start">
      <div
        role="radiogroup"
        aria-label={t("translate.style.title")}
        className="gum-tabs !p-0"
      >
        {STYLES.map((id) => (
          <button
            key={id}
            type="button"
            role="radio"
            aria-checked={style === id}
            onClick={() => updateSetting("translate_style", id)}
          >
            {t(`translate.style.${id}`)}
          </button>
        ))}
      </div>
      <div className="flex flex-col gap-2 text-[13.5px] leading-[1.55]">
        <p
          dir="rtl"
          lang="fa"
          className="max-w-[86%] self-end rounded-[18px] rounded-ee-[6px] bg-wash px-4 py-2 text-ink-2"
        >
          {SAID}
        </p>
        {/* Room for two lines, so nothing below moves between styles. */}
        <div dir="ltr" className="flex min-h-[58px] items-start">
          <p
            key={style}
            aria-live="polite"
            className="gum-said max-w-[86%] rounded-[18px] rounded-es-[6px] px-4 py-2"
          >
            {t(`translate.sample.${style}`)}
          </p>
        </div>
      </div>
    </div>
  );
};
