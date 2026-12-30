import React, { useState } from "react";
import { useTranslation } from "react-i18next";
import { type } from "@tauri-apps/plugin-os";
import { TranslateSettings } from "@/components/translate/TranslateSettings";
import { UpdateSettings } from "@/components/updates/UpdateSettings";
import { isChinese } from "@/lib/utils/languageSuggestions";
import { useSettings } from "../../../hooks/useSettings";
import { SettingsGroup } from "../../ui/SettingsGroup";
import { AccelerationSelector } from "../AccelerationSelector";
import { AirPodsMode } from "../AirPodsMode";
import { AppendTrailingSpace } from "../AppendTrailingSpace";
import { AudioFeedback } from "../AudioFeedback";
import { AutoSubmit } from "../AutoSubmit";
import { AutostartToggle } from "../AutostartToggle";
import { ChannelSelector } from "../ChannelSelector";
import { ChineseScriptSetting } from "../ChineseScript";
import { ClipboardHandlingSetting } from "../ClipboardHandling";
import { ExperimentalToggle } from "../ExperimentalToggle";
import { FillerWordRemoval } from "../FillerWordRemoval";
import { HistoryLimit } from "../HistoryLimit";
import { LanguageDetection } from "../LanguageDetection";
import { LazyStreamClose } from "../LazyStreamClose";
import { LongFormChunking } from "../LongFormChunking";
import { MicrophoneSelector } from "../MicrophoneSelector";
import { ModelUnloadTimeoutSetting } from "../ModelUnloadTimeout";
import { MuteWhileRecording } from "../MuteWhileRecording";
import { OutputDeviceSelector } from "../OutputDeviceSelector";
import { PasteMethodSetting } from "../PasteMethod";
import { PreferredLanguages } from "../PreferredLanguages";
import { RecordingRetentionPeriodSelector } from "../RecordingRetentionPeriod";
import { ShortcutActivationSetting } from "../ShortcutActivation";
import { ShortcutInput } from "../ShortcutInput";
import { ShowOverlay } from "../ShowOverlay";
import { ShowTrayIcon } from "../ShowTrayIcon";
import { StartHidden } from "../StartHidden";
import { TypingToolSetting } from "../TypingTool";
import { VadBackendSelector } from "../VadBackendSelector";
import { VoiceActivityDetection } from "../VoiceActivityDetection";
import { VolumeSlider } from "../VolumeSlider";
import { KeyboardImplementationSelector } from "../debug/KeyboardImplementationSelector";
import { ModelSettingsCard } from "./ModelSettingsCard";

const TABS = ["dictation", "translate", "typing", "sound", "app"] as const;

const Dictation: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  const isLinux = type() === "linux";
  // Only for Chinese speakers, or anyone who already picked a script.
  const speaksChinese =
    (getSetting("spoken_languages") ?? []).some(isChinese) ||
    (getSetting("chinese_script") ?? "as_transcribed") !== "as_transcribed";
  return (
    <>
      <SettingsGroup>
        <ShortcutInput shortcutId="transcribe" grouped />
        <ShortcutActivationSetting grouped />
        <ShortcutInput shortcutId="record_note" grouped />
        {/* Cancel shortcut remains hidden on Linux because of dynamic shortcut instability. */}
        {!isLinux && <ShortcutInput shortcutId="cancel" grouped />}
      </SettingsGroup>
      <SettingsGroup title={t("settings.languages.title")}>
        <PreferredLanguages grouped />
        {speaksChinese && <ChineseScriptSetting grouped />}
      </SettingsGroup>
      <ModelSettingsCard />
    </>
  );
};

const Typing: React.FC = () => {
  const { t } = useTranslation();
  return (
    <>
      <SettingsGroup title={t("settings.advanced.groups.output")}>
        <PasteMethodSetting grouped />
        <TypingToolSetting grouped />
        <ClipboardHandlingSetting grouped />
        <AutoSubmit grouped />
        <AppendTrailingSpace grouped />
        <FillerWordRemoval grouped />
      </SettingsGroup>
      <SettingsGroup title={t("settings.advanced.groups.history")}>
        <HistoryLimit grouped />
        <RecordingRetentionPeriodSelector grouped />
      </SettingsGroup>
    </>
  );
};

const Sound: React.FC = () => {
  const { audioFeedbackEnabled } = useSettings();
  return (
    <SettingsGroup>
      <MicrophoneSelector grouped />
      <ChannelSelector grouped />
      <VoiceActivityDetection grouped />
      <MuteWhileRecording grouped />
      <AudioFeedback grouped />
      <OutputDeviceSelector grouped disabled={!audioFeedbackEnabled} />
      <VolumeSlider disabled={!audioFeedbackEnabled} />
    </SettingsGroup>
  );
};

const App: React.FC = () => {
  const { t } = useTranslation();
  const { getSetting } = useSettings();
  return (
    <>
      <SettingsGroup>
        <AutostartToggle grouped />
        <StartHidden grouped />
        <ShowTrayIcon grouped />
        <ShowOverlay grouped />
        <ModelUnloadTimeoutSetting grouped />
        <LongFormChunking grouped />
        <ExperimentalToggle grouped />
      </SettingsGroup>
      {getSetting("experimental_enabled") && (
        <SettingsGroup title={t("settings.advanced.groups.experimental")}>
          <KeyboardImplementationSelector grouped />
          <AccelerationSelector grouped />
          <LazyStreamClose grouped />
          <AirPodsMode grouped />
          <VadBackendSelector grouped />
          <LanguageDetection grouped />
        </SettingsGroup>
      )}
      <UpdateSettings />
    </>
  );
};

const PAGES = {
  dictation: Dictation,
  translate: TranslateSettings,
  typing: Typing,
  sound: Sound,
  app: App,
};

/** Every setting on one page, a tab at a time. */
export const GeneralSettings: React.FC = () => {
  const { t } = useTranslation();
  const [tab, setTab] = useState<(typeof TABS)[number]>("dictation");
  const Page = PAGES[tab];
  return (
    <div className="max-w-3xl w-full mx-auto space-y-5">
      <div role="tablist" className="gum-tabs">
        {TABS.map((id) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
          >
            {t(`settings.tabs.${id}`)}
          </button>
        ))}
      </div>
      <Page />
    </div>
  );
};
