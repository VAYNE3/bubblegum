import React, { useCallback, useEffect, useMemo, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { ArrowUpRight, Check, Copy, Download } from "lucide-react";
import {
  commands,
  events,
  type HistoryEntry,
  type RecordingPhase,
  type UsageDay,
} from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { DUO_MODEL_ID, useEnglishModel } from "@/lib/models/duo";
import { formatModelSize } from "@/lib/utils/format";
import { useModelStore } from "@/stores/modelStore";
import { formatDateTime } from "@/utils/dateFormat";
import { Gum } from "../icons/Gum";
import { copyToClipboard } from "../settings/history/clipboard";
import { Keycaps } from "../shared/Keycaps";
import { DotDays, DotNumber, Ruler } from "./instruments";
import { summarize, TYPING_WPM } from "./usage";

const RECENT = 3;
const LANGUAGES = ["auto", "fa", "en"] as const;

/** What was dictated, kept fresh while the page is open. */
const useDictations = () => {
  const [usage, setUsage] = useState<UsageDay[]>([]);
  const [recent, setRecent] = useState<HistoryEntry[] | null>(null);

  const refresh = useCallback(async () => {
    const [days, page] = await Promise.all([
      commands.getUsage(),
      commands.getHistoryEntries(null, RECENT),
    ]);
    if (days.status === "ok") setUsage(days.data);
    setRecent(page.status === "ok" ? page.data.entries : []);
  }, []);

  useEffect(() => {
    void refresh();
    const unlisten = events.historyUpdatePayload.listen(() => void refresh());
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [refresh]);

  return { usage, recent };
};

const useRecordingPhase = () => {
  const [phase, setPhase] = useState<RecordingPhase | null>(null);
  useEffect(() => {
    const unlisten = events.recordingStateEvent.listen((e) =>
      setPhase(e.payload.phase),
    );
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);
  return phase;
};

export const Home: React.FC<{ onShowHistory: () => void }> = ({
  onShowHistory,
}) => {
  const { t, i18n } = useTranslation();
  const { getSetting, updateSetting } = useSettings();
  const os = useOsType();
  const { usage, recent } = useDictations();
  const listening = useRecordingPhase() === "started";
  const duo = useModelStore((s) => s.currentModel) === DUO_MODEL_ID;

  const stats = useMemo(() => summarize(usage), [usage]);
  const number = (n: number) => n.toLocaleString(i18n.language);

  const binding = getSetting("bindings")?.transcribe?.current_binding ?? "";
  const activation = getSetting("shortcut_activation") ?? "hold_or_toggle";
  const language = getSetting("selected_language") ?? "auto";

  return (
    <div className="gum-home">
      <section className="gum-hero" data-listening={listening || undefined}>
        <div className="gum-hero-text">
          <h1>{listening ? t("home.listening") : t("home.ready")}</h1>
          {binding && (
            <p>
              <Trans
                i18nKey={`home.${activation}`}
                components={{
                  keys: <Keycaps binding={binding} osType={os} size="line" />,
                }}
              />
            </p>
          )}
          {duo && (
            <div
              role="radiogroup"
              aria-label={t("home.language")}
              className="gum-pills"
            >
              {LANGUAGES.map((code) => (
                <button
                  key={code}
                  type="button"
                  role="radio"
                  aria-checked={language === code}
                  onClick={() => updateSetting("selected_language", code)}
                >
                  {t(`home.languages.${code}`)}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="gum-hero-bubble">
          <Gum />
        </div>
      </section>

      <Stat
        label={t("home.wordsToday")}
        note={t("home.total", { words: number(stats.total) })}
      >
        <DotNumber value={String(stats.today)} />
      </Stat>
      <Stat label={t("home.pace")} note={t("home.paceNote")}>
        <DotNumber value={String(stats.pace)} />
        <Ruler value={stats.pace} note={TYPING_WPM} max={200} />
      </Stat>
      <Stat label={t("home.saved")} note={t("home.savedNote")}>
        <DotNumber value={String(stats.saved)} />
      </Stat>

      <section className="gum-card gum-activity">
        <header>
          <h2>{t("home.activity")}</h2>
          <p>
            <b>{number(stats.streak)}</b> {t("home.streak")}
          </p>
        </header>
        <DotDays
          days={stats.days}
          label={t("home.activityLabel", {
            words: number(Math.max(...stats.days)),
          })}
        />
      </section>

      {duo && <EnglishEngine />}

      <section className="gum-card gum-recent">
        <header>
          <h2>{t("home.recent")}</h2>
          <button
            type="button"
            className="gum-round"
            onClick={onShowHistory}
            aria-label={t("home.seeAll")}
            title={t("home.seeAll")}
          >
            <ArrowUpRight
              size={18}
              strokeWidth={1.6}
              className="rtl:-scale-x-100"
            />
          </button>
        </header>
        {recent?.length === 0 && <p className="gum-empty">{t("home.empty")}</p>}
        <ul>
          {recent?.map((entry) => (
            <Recent key={entry.id} entry={entry} />
          ))}
        </ul>
      </section>
    </div>
  );
};

const Stat: React.FC<{
  label: string;
  note: string;
  children: React.ReactNode;
}> = ({ label, note, children }) => (
  <section className="gum-card gum-stat">
    <h2>{label}</h2>
    <div>{children}</div>
    <p>{note}</p>
  </section>
);

const Recent: React.FC<{ entry: HistoryEntry }> = ({ entry }) => {
  const { t, i18n } = useTranslation();
  const [copied, setCopied] = useState(false);
  const text = (entry.post_processed_text ?? entry.transcription_text).trim();

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1600);
    return () => window.clearTimeout(timer);
  }, [copied]);

  return (
    <li>
      <div className="min-w-0 flex-1">
        <p dir="auto" className="line-clamp-2">
          {text || t("settings.history.notTranscribed")}
        </p>
        <time>{formatDateTime(String(entry.timestamp), i18n.language)}</time>
      </div>
      {text && (
        <button
          type="button"
          className="gum-round"
          aria-label={t("settings.history.copyToClipboard")}
          title={t("settings.history.copyToClipboard")}
          onClick={async () => setCopied(await copyToClipboard(text))}
        >
          {copied ? <Check size={16} /> : <Copy size={16} strokeWidth={1.6} />}
        </button>
      )}
    </li>
  );
};

/** The accurate English half: a download the first time, then just its state. */
const EnglishEngine: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { model, percent, failed, download } = useEnglishModel();
  if (!model) return null;
  const size = formatModelSize(model.size_mb);
  const downloading = percent !== null;

  return (
    <section className="gum-card gum-english">
      <header>
        <h2>{t("home.engine.english")}</h2>
        {!model.is_downloaded && !downloading && (
          <button
            type="button"
            className="gum-round gum-round-ink"
            onClick={download}
            aria-label={t("home.engine.get")}
            title={t("home.engine.get")}
          >
            <Download size={17} strokeWidth={1.7} />
          </button>
        )}
      </header>
      <strong>{t("home.engine.name")}</strong>
      {downloading && (
        <div className="gum-progress" aria-hidden="true">
          <i style={{ width: `${percent}%` }} />
        </div>
      )}
      <p role="status">
        {model.is_downloaded
          ? t("home.engine.ready")
          : downloading
            ? t("home.engine.downloading", {
                percent: percent.toLocaleString(i18n.language),
                size,
              })
            : failed
              ? t("home.engine.failed")
              : t("home.engine.small", { size })}
      </p>
    </section>
  );
};
