import React, { useState, useEffect } from "react";
import { getVersion } from "@tauri-apps/api/app";

import { UpdateChip } from "../updates/UpdateChip";
import ModelSelector from "../model-selector";
import NoticeChip from "./NoticeChip";
import TranscriptionStatus from "./TranscriptionStatus";

interface FooterProps {
  onShowHistory: () => void;
}

const Footer: React.FC<FooterProps> = ({ onShowHistory }) => {
  const [version, setVersion] = useState("");

  useEffect(() => {
    const fetchVersion = async () => {
      try {
        const appVersion = await getVersion();
        setVersion(appVersion);
      } catch (error) {
        console.error("Failed to get app version:", error);
        setVersion("0.1.2");
      }
    };

    fetchVersion();
  }, []);

  return (
    <div className="col-span-full">
      <div className="flex justify-between items-center text-xs px-5 py-2 text-ink-2">
        <div className="flex items-center gap-4">
          <ModelSelector />
          <TranscriptionStatus onShowHistory={onShowHistory} />
        </div>

        <div className="flex items-center gap-3">
          {/* eslint-disable-next-line i18next/no-literal-string */}
          <span>v{version}</span>
          <UpdateChip />
          <NoticeChip />
        </div>
      </div>
    </div>
  );
};

export default Footer;
