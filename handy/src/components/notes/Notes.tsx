import React, { useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { Mic, Plus, Search, Square } from "lucide-react";
import { commands } from "@/bindings";
import { useOsType } from "@/hooks/useOsType";
import { useSettings } from "@/hooks/useSettings";
import { useNoteStore } from "@/stores/noteStore";
import { useNoticeStore } from "@/stores/noticeStore";
import { Keycaps } from "../shared/Keycaps";
import { Connections } from "./Connections";
import { NoteView } from "./NoteView";
import { clock, when } from "./time";

/** Starts recording, into a note or a new one, and says so if it can't. */
const useRecord = () => {
  const { t } = useTranslation();
  const record = useNoteStore((s) => s.record);
  const notify = useNoticeStore((s) => s.notify);
  return async (id?: number) => {
    const failed = await record(id);
    if (failed !== null)
      notify({
        title: t("errors.noteRecordingFailedTitle"),
        detail: failed || undefined,
      });
  };
};

/** The recording's clock, ticking once a second. */
const Elapsed: React.FC<{ zeroAt: number }> = ({ zeroAt }) => {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, []);
  return <time className="gum-elapsed">{clock(now - zeroAt)}</time>;
};

/** What is being heard, and the way to end it. */
const Listening: React.FC = () => {
  const { t } = useTranslation();
  const recording = useNoteStore((s) => s.recording);
  const open = useNoteStore((s) => s.open);
  const show = useNoteStore((s) => s.show);
  if (!recording) return null;
  const { note_id, zero_at, finishing, microphone, system_audio } = recording;
  const heard = finishing
    ? "finishing"
    : microphone && system_audio
      ? "both"
      : system_audio
        ? "computer"
        : microphone
          ? "you"
          : "starting";
  return (
    <section className="gum-listening" role="status">
      <button
        type="button"
        className="min-w-0 flex-1 text-start"
        disabled={open?.note.id === note_id}
        onClick={() => void show(note_id)}
      >
        <strong>{t(`notes.hearing.${heard}`)}</strong>
        <span>{t(`notes.hearing.${heard}Note`)}</span>
      </button>
      {!finishing && (
        <>
          <Elapsed zeroAt={zero_at} />
          <StopButton />
        </>
      )}
    </section>
  );
};

const StopButton: React.FC = () => {
  const { t } = useTranslation();
  return (
    <button
      type="button"
      className="gum-key"
      onClick={() => void commands.stopNoteRecording()}
    >
      <Square size={13} fill="currentColor" />
      {t("notes.stop")}
    </button>
  );
};

const Welcome: React.FC<{ onRecord: () => void }> = ({ onRecord }) => {
  const { t } = useTranslation();
  const os = useOsType();
  const { getSetting } = useSettings();
  const recording = useNoteStore((s) => s.recording);
  const create = useNoteStore((s) => s.create);
  const binding = getSetting("bindings")?.record_note?.current_binding;
  return (
    <div className="gum-notes-start">
      <section className="gum-hero gum-notes-hero">
        <div className="gum-hero-text">
          <h1>{t("notes.hero")}</h1>
          <p>{t("notes.heroNote")}</p>
          <div className="gum-keys">
            {!recording && (
              <button type="button" className="gum-key" onClick={onRecord}>
                <Mic size={16} strokeWidth={1.7} />
                {t("notes.record")}
              </button>
            )}
            <button
              type="button"
              className="gum-key gum-key-quiet"
              onClick={() => void create()}
            >
              {t("notes.write")}
            </button>
          </div>
          {binding && (
            <p>
              <Trans
                i18nKey="notes.shortcut"
                components={{
                  keys: <Keycaps binding={binding} osType={os} size="line" />,
                }}
              />
            </p>
          )}
        </div>
      </section>
      <Connections />
      <p className="gum-consent">{t("notes.consent")}</p>
    </div>
  );
};

export const Notes: React.FC = () => {
  const { t, i18n } = useTranslation();
  const { cards, more, query, open, recording } = useNoteStore();
  const { refresh, search, show, create, loadMore } = useNoteStore.getState();
  const record = useRecord();

  // Claude or ChatGPT may have written while the window was in the back.
  useEffect(() => {
    const look = () => {
      void refresh();
      const id = useNoteStore.getState().open?.note.id;
      if (id !== undefined) void show(id);
    };
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [refresh, show]);

  return (
    <div className="gum-notes">
      <aside className="gum-card gum-notes-list">
        <header>
          <label className="gum-search">
            <Search size={15} strokeWidth={1.7} aria-hidden="true" />
            <input
              type="search"
              dir="auto"
              value={query}
              placeholder={t("notes.search")}
              aria-label={t("notes.search")}
              onChange={(e) => search(e.target.value)}
            />
          </label>
          <button
            type="button"
            className="gum-round gum-round-ink"
            aria-label={t("notes.new")}
            title={t("notes.new")}
            onClick={() => void create()}
          >
            <Plus size={18} strokeWidth={1.7} />
          </button>
        </header>
        {cards?.length === 0 && (
          <p className="gum-empty">
            {query ? t("notes.noMatch") : t("notes.empty")}
          </p>
        )}
        <ul>
          {cards?.map((card) => (
            <li key={card.id}>
              <button
                type="button"
                aria-current={open?.note.id === card.id || undefined}
                onClick={() => void show(card.id)}
              >
                <strong dir="auto">
                  {card.title.trim() || t("notes.untitled")}
                </strong>
                {card.preview && <span dir="auto">{card.preview}</span>}
                <time>
                  {recording?.note_id === card.id
                    ? t("notes.recordingNow")
                    : [
                        when(card.created_at, i18n.language),
                        card.duration_ms > 0 && clock(card.duration_ms),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                </time>
              </button>
            </li>
          ))}
        </ul>
        {more && (
          <button type="button" className="gum-more" onClick={loadMore}>
            {t("notes.more")}
          </button>
        )}
      </aside>
      <div className="gum-notes-main">
        <Listening />
        {open ? (
          <NoteView
            key={open.note.id}
            open={open}
            onRecord={() => void record(open.note.id)}
          />
        ) : (
          <Welcome onRecord={() => void record()} />
        )}
      </div>
    </div>
  );
};
