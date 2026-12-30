import React, { useEffect, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { commands, events } from "@/bindings";
import { useSettings } from "../../hooks/useSettings";
import { findReleaseNoteToShow, headline } from "./releaseNotes";
import type { ReleaseNote } from "./releaseNotes";
import { WhatsNewModal } from "./WhatsNewModal";

export const WhatsNewGate: React.FC = () => {
  const { settings, isLoading, updateSetting } = useSettings();
  const [note, setNote] = useState<ReleaseNote | null>(null);
  const [isOpen, setIsOpen] = useState(false);
  const dismissedVersionRef = useRef<string | null>(null);
  const told = useRef(false);

  useEffect(() => {
    if (isLoading || !settings || !settings.show_whats_new_on_update) {
      setIsOpen(false);
      setNote(null);
      return;
    }

    let cancelled = false;

    const loadReleaseNote = async () => {
      try {
        const currentVersion = await getVersion();
        if (cancelled) return;

        const releaseNote = findReleaseNoteToShow({
          currentVersion,
          lastSeenVersion: settings.whats_new_last_seen_version ?? "",
        });

        if (
          !releaseNote ||
          dismissedVersionRef.current === releaseNote.version
        ) {
          setIsOpen(false);
          setNote(null);
          return;
        }

        setNote(releaseNote);
        setIsOpen(true);
      } catch (error) {
        console.error("Failed to load release notes:", error);
      }
    };

    void loadReleaseNote();

    return () => {
      cancelled = true;
    };
  }, [
    isLoading,
    settings,
    settings?.show_whats_new_on_update,
    settings?.whats_new_last_seen_version,
  ]);

  // The app updates itself out of sight, so its window may stay closed for
  // days. Then the news comes up once, after the next dictation; a click
  // opens the window, where this is waiting.
  useEffect(() => {
    if (!note || !isOpen) return;
    let current = true;
    const unlisten = events.transcriptionCompleteEvent.listen(({ payload }) => {
      if (told.current || payload.outcome !== "typed") return;
      setTimeout(async () => {
        if (await getCurrentWindow().isVisible()) return;
        if (!current || told.current) return;
        told.current = await commands.announceNews(headline(note));
      }, 900);
    });
    return () => {
      current = false;
      void unlisten.then((stop) => stop());
    };
  }, [note, isOpen]);

  const dismiss = () => {
    if (!note) return;

    dismissedVersionRef.current = note.version;
    setIsOpen(false);
    void updateSetting("whats_new_last_seen_version", note.version);
  };

  if (!note) return null;

  return <WhatsNewModal note={note} open={isOpen} onDismiss={dismiss} />;
};
