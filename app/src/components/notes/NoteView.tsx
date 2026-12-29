import React, { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import {
  ArrowLeft,
  Check,
  Copy,
  Mic,
  PencilLine,
  Sparkles,
  Trash2,
} from "lucide-react";
import { commands, type OpenNote } from "@/bindings";
import { useNoteStore } from "@/stores/noteStore";
import { formatDateTime } from "@/utils/dateFormat";
import { copyToClipboard } from "../settings/history/clipboard";
import { Button } from "../ui/Button";
import { Dialog } from "../ui/Dialog";
import { SummaryText } from "./SummaryText";
import { toggleTask } from "./tasks";
import { clock } from "./time";

const SAVE_AFTER = 500;
const TABS = ["body", "summary", "transcript"] as const;
type Tab = (typeof TABS)[number];

/**
 * Text being typed, saved a moment after the last key and on the way out.
 * What is saved elsewhere shows up here unless the user is mid-sentence.
 */
const useDraft = (saved: string, save: (text: string) => Promise<void>) => {
  const [text, setText] = useState(saved);
  const pending = useRef<string | null>(null);
  const timer = useRef<number>();
  const saveRef = useRef(save);
  saveRef.current = save;

  const flush = useCallback(async () => {
    window.clearTimeout(timer.current);
    const text = pending.current;
    pending.current = null;
    if (text !== null) await saveRef.current(text);
  }, []);
  useEffect(() => {
    if (pending.current === null) setText(saved);
  }, [saved]);
  useEffect(() => {
    // Closing the window only hides it, but quitting doesn't wait.
    const save = () => void flush();
    window.addEventListener("blur", save);
    return () => {
      window.removeEventListener("blur", save);
      save();
    };
  }, [flush]);

  const change = (next: string) => {
    setText(next);
    pending.current = next;
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => void flush(), SAVE_AFTER);
  };
  return { text, change, flush };
};

export const NoteView: React.FC<{ open: OpenNote; onRecord: () => void }> = ({
  open: { note, segments },
  onRecord,
}) => {
  const { t, i18n } = useTranslation();
  const recording = useNoteStore((s) => s.recording);
  const { patch, show, remove } = useNoteStore.getState();
  const isRecording = recording?.note_id === note.id;
  const [tab, setTab] = useState<Tab>(
    note.summary
      ? "summary"
      : segments.length && !note.body
        ? "transcript"
        : "body",
  );
  const [copied, setCopied] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const title = useDraft(note.title, (text) => patch(note.id, { title: text }));
  const body = useDraft(note.body, (text) => patch(note.id, { body: text }));

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1600);
    return () => window.clearTimeout(timer);
  }, [copied]);

  const copy = async () => {
    const text = await commands.noteMarkdown(note.id);
    if (text.status === "ok") setCopied(await copyToClipboard(text.data));
  };

  return (
    <article className="gum-card gum-note">
      <header>
        <button
          type="button"
          className="gum-round"
          aria-label={t("notes.back")}
          title={t("notes.back")}
          onClick={() => void show(null)}
        >
          <ArrowLeft size={17} strokeWidth={1.6} className="rtl:-scale-x-100" />
        </button>
        <p className="min-w-0 flex-1 truncate">
          {formatDateTime(
            String(Math.floor(note.created_at / 1000)),
            i18n.language,
          )}
          {note.duration_ms > 0 && ` · ${clock(note.duration_ms)}`}
        </p>
        {!recording && (
          <button
            type="button"
            className="gum-round"
            aria-label={t(segments.length ? "notes.goOn" : "notes.record")}
            title={t(segments.length ? "notes.goOn" : "notes.record")}
            onClick={onRecord}
          >
            <Mic size={16} strokeWidth={1.6} />
          </button>
        )}
        <button
          type="button"
          className="gum-round"
          aria-label={t("notes.copy")}
          title={t("notes.copy")}
          onClick={() => void copy()}
        >
          {copied ? <Check size={16} /> : <Copy size={16} strokeWidth={1.6} />}
        </button>
        <button
          type="button"
          className="gum-round"
          aria-label={t("notes.delete")}
          title={t("notes.delete")}
          onClick={() => setDeleting(true)}
        >
          <Trash2 size={16} strokeWidth={1.6} />
        </button>
      </header>
      <input
        className="gum-note-title"
        dir="auto"
        value={title.text}
        placeholder={t("notes.untitled")}
        aria-label={t("notes.title")}
        onChange={(e) => title.change(e.target.value)}
      />
      <div role="tablist" className="gum-tabs">
        {TABS.map((id) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
          >
            {t(`notes.tabs.${id}`)}
          </button>
        ))}
      </div>
      {tab === "body" && (
        <textarea
          className="gum-note-text"
          dir="auto"
          autoFocus
          value={body.text}
          placeholder={t(isRecording ? "notes.typeAlong" : "notes.type")}
          aria-label={t("notes.tabs.body")}
          onChange={(e) => body.change(e.target.value)}
        />
      )}
      {tab === "summary" && (
        <Summary
          key={note.summary}
          open={{ note, segments }}
          // What was just typed belongs in it too.
          beforeWriting={async () => {
            await title.flush();
            await body.flush();
          }}
          isRecording={isRecording}
        />
      )}
      {tab === "transcript" && (
        <Transcript segments={segments} live={isRecording} />
      )}
      <Dialog
        open={deleting}
        title={t("notes.deleteTitle")}
        description={t("notes.deleteNote")}
        closeLabel={t("common.close")}
        onOpenChange={setDeleting}
        footer={
          <Button variant="danger" onClick={() => void remove(note.id)}>
            {t("notes.delete")}
          </Button>
        }
      >
        {null}
      </Dialog>
    </article>
  );
};

const Summary: React.FC<{
  open: OpenNote;
  beforeWriting: () => Promise<void>;
  isRecording: boolean;
}> = ({ open: { note, segments }, beforeWriting, isRecording }) => {
  const { t } = useTranslation();
  const writing = useNoteStore((s) => s.summarizing);
  const { summarize, patch } = useNoteStore.getState();
  const [failed, setFailed] = useState<string | null>(null);
  const [editing, setEditing] = useState<string | null>(null);
  const hasMaterial = segments.length > 0 || note.body.trim() !== "";

  const write = async () => {
    setFailed(null);
    await beforeWriting();
    setFailed(await summarize(note.id));
  };

  if (writing === note.id)
    return (
      <p className="gum-note-hint" role="status">
        {t("notes.summary.writing")}
      </p>
    );

  return (
    <div className="gum-note-scroll">
      {editing !== null ? (
        <textarea
          className="gum-note-text"
          dir="auto"
          autoFocus
          value={editing}
          aria-label={t("notes.tabs.summary")}
          onChange={(e) => setEditing(e.target.value)}
        />
      ) : note.summary ? (
        <SummaryText
          markdown={note.summary}
          onToggle={(line) =>
            void patch(note.id, { summary: toggleTask(note.summary, line) })
          }
        />
      ) : (
        <p className="gum-note-hint">
          {t(
            isRecording
              ? "notes.summary.later"
              : hasMaterial
                ? "notes.summary.none"
                : "notes.summary.nothing",
          )}
        </p>
      )}
      {failed !== null && (
        <p className="gum-note-hint" role="alert">
          {failed === "no_model" ? t("notes.summary.noModel") : failed}
        </p>
      )}
      <div className="gum-keys">
        {editing !== null ? (
          <button
            type="button"
            className="gum-key"
            onClick={() => {
              void patch(note.id, { summary: editing });
              setEditing(null);
            }}
          >
            <Check size={15} />
            {t("notes.summary.save")}
          </button>
        ) : (
          <>
            <button
              type="button"
              className="gum-key"
              disabled={!hasMaterial || isRecording || writing !== null}
              onClick={() => void write()}
            >
              <Sparkles size={15} strokeWidth={1.7} />
              {t(note.summary ? "notes.summary.again" : "notes.summary.write")}
            </button>
            {note.summary && (
              <button
                type="button"
                className="gum-key gum-key-quiet"
                onClick={() => setEditing(note.summary)}
              >
                <PencilLine size={15} strokeWidth={1.7} />
                {t("notes.summary.edit")}
              </button>
            )}
          </>
        )}
      </div>
    </div>
  );
};

const Transcript: React.FC<{
  segments: OpenNote["segments"];
  live: boolean;
}> = ({ segments, live }) => {
  const { t } = useTranslation();
  const box = useRef<HTMLDivElement>(null);
  /** Follows the talk until the reader scrolls up. */
  const follows = useRef(live);

  useEffect(() => {
    if (follows.current)
      box.current?.scrollTo({ top: box.current.scrollHeight });
  }, [segments.length]);

  if (!segments.length)
    return (
      <p className="gum-note-hint">
        {t(live ? "notes.transcript.waiting" : "notes.transcript.none")}
      </p>
    );
  return (
    <div
      ref={box}
      className="gum-note-scroll gum-transcript"
      onScroll={({ currentTarget: el }) => {
        follows.current =
          live && el.scrollHeight - el.scrollTop - el.clientHeight < 60;
      }}
    >
      {segments.map((segment, i) => (
        <div key={segment.id} data-speaker={segment.speaker}>
          {segments[i - 1]?.speaker !== segment.speaker && (
            <h3>
              {t(`notes.speaker.${segment.speaker}`)}
              <time>{clock(segment.start_ms)}</time>
            </h3>
          )}
          <p dir="auto">{segment.text}</p>
        </div>
      ))}
    </div>
  );
};
