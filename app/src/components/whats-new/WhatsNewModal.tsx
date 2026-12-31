import React from "react";
import { useTranslation } from "react-i18next";
import { Dialog } from "../ui";
import { Button } from "../ui/Button";
import { MarkdownContent } from "./MarkdownContent";
import { TranslateGuide } from "./TranslateGuide";
import type { ReleaseNote } from "./releaseNotes";

/** Versions with something to learn show how, above their notes. */
const GUIDES: Record<string, React.FC> = { "1.2.0": TranslateGuide };

interface WhatsNewModalProps {
  note: ReleaseNote;
  open: boolean;
  onDismiss: () => void;
}

export const WhatsNewModal: React.FC<WhatsNewModalProps> = ({
  note,
  open,
  onDismiss,
}) => {
  const { t } = useTranslation();
  const Guide = note.covers.map((version) => GUIDES[version]).find(Boolean);

  return (
    <Dialog
      open={open}
      title={t("whatsNew.title", { version: note.version })}
      closeLabel={t("common.close")}
      onOpenChange={(nextOpen) => {
        if (!nextOpen) onDismiss();
      }}
      className="sm:max-w-xl"
      footer={
        <Button variant="primary" size="md" onClick={onDismiss}>
          {t("whatsNew.done")}
        </Button>
      }
    >
      <div className="flex flex-col gap-5 pt-1">
        {Guide && <Guide />}
        <MarkdownContent markdown={note.markdown} />
      </div>
    </Dialog>
  );
};
