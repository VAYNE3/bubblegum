import React, { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Copy } from "lucide-react";
import {
  commands,
  type NoteClient,
  type NoteConnections,
  type Result,
} from "@/bindings";
import { copyToClipboard } from "../settings/history/clipboard";

/** Lets the AI apps on this computer read the notes. Off until asked. */
export const Connections: React.FC = () => {
  const { t } = useTranslation();
  const [state, setState] = useState<NoteConnections | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  /** The app that was just connected and has to be restarted. */
  const [fresh, setFresh] = useState<NoteClient | null>(null);

  const take = (result: Result<NoteConnections, string>) => {
    if (result.status === "ok") setState(result.data);
    setFailed(result.status === "error" ? result.error : null);
    return result.status === "ok";
  };
  useEffect(() => {
    void commands.getNoteConnections().then(take);
  }, []);

  return (
    <section className="gum-card gum-connect">
      <header>
        <h2>{t("notes.connect.title")}</h2>
      </header>
      <p>{t("notes.connect.note")}</p>
      <ul>
        {state?.clients.map(({ client, installed, connected }) => (
          <li key={client}>
            <div className="min-w-0 flex-1">
              <strong>{t(`notes.connect.${client}`)}</strong>
              <p role="status">
                {connected
                  ? fresh === client
                    ? t("notes.connect.restart")
                    : t("notes.connect.on")
                  : installed
                    ? t(`notes.connect.${client}Note`)
                    : t("notes.connect.missing")}
              </p>
            </div>
            <button
              type="button"
              className={connected ? "gum-key gum-key-quiet" : "gum-key"}
              disabled={!installed && !connected}
              onClick={async () => {
                const done = take(
                  await commands.setNoteConnection(client, !connected),
                );
                setFresh(done && !connected ? client : null);
              }}
            >
              {t(connected ? "notes.connect.off" : "notes.connect.connect")}
            </button>
          </li>
        ))}
        {state && (
          <>
            <CopyRow
              title={t("notes.connect.claudeCode")}
              note={t("notes.connect.claudeCodeNote")}
              text={state.claude_code_command}
            />
            <CopyRow
              title={t("notes.connect.other")}
              note={t("notes.connect.otherNote")}
              text={state.json}
            />
          </>
        )}
      </ul>
      {failed && <p role="alert">{failed}</p>}
    </section>
  );
};

const CopyRow: React.FC<{ title: string; note: string; text: string }> = ({
  title,
  note,
  text,
}) => {
  const { t } = useTranslation();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 1600);
    return () => window.clearTimeout(timer);
  }, [copied]);
  return (
    <li>
      <div className="min-w-0 flex-1">
        <strong>{title}</strong>
        <p>{note}</p>
      </div>
      <button
        type="button"
        className="gum-round"
        aria-label={t("notes.connect.copy")}
        title={t("notes.connect.copy")}
        onClick={async () => setCopied(await copyToClipboard(text))}
      >
        {copied ? <Check size={16} /> : <Copy size={16} strokeWidth={1.6} />}
      </button>
    </li>
  );
};
