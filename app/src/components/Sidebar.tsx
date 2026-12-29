import React from "react";
import { useTranslation } from "react-i18next";
import {
  AudioLines,
  BookOpen,
  FlaskConical,
  History,
  Info,
  Layers,
  NotebookPen,
  Settings2,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import type { LucideIcon } from "lucide-react";
import type { AppSettings } from "@/bindings";
import { useSettings } from "../hooks/useSettings";
import {
  GeneralSettings,
  AdvancedSettings,
  DictionarySettings,
  HistorySettings,
  AboutSettings,
  PostProcessingSettings,
  ModelsSettings,
} from "./settings";

import { Notes } from "./notes/Notes";

export type SidebarSection = keyof typeof SECTIONS_CONFIG;

interface SectionConfig {
  labelKey: string;
  icon: LucideIcon;
  /** `null` when App renders the section itself, with its handlers. */
  component: React.ComponentType | null;
  enabled?: (settings: AppSettings | null) => boolean;
}

export const SECTIONS_CONFIG = {
  home: { labelKey: "sidebar.home", icon: AudioLines, component: null },
  notes: { labelKey: "sidebar.notes", icon: NotebookPen, component: Notes },
  history: {
    labelKey: "sidebar.history",
    icon: History,
    component: HistorySettings,
  },
  dictionary: {
    labelKey: "sidebar.dictionary",
    icon: BookOpen,
    component: DictionarySettings,
  },
  postprocessing: {
    labelKey: "sidebar.postProcessing",
    icon: Sparkles,
    component: PostProcessingSettings,
  },
  models: {
    labelKey: "sidebar.models",
    icon: Layers,
    component: ModelsSettings,
  },
  general: {
    labelKey: "sidebar.general",
    icon: SlidersHorizontal,
    component: GeneralSettings,
  },
  advanced: {
    labelKey: "sidebar.advanced",
    icon: Settings2,
    component: AdvancedSettings,
  },
  debug: {
    labelKey: "sidebar.debug",
    icon: FlaskConical,
    component: null,
    enabled: (settings) => settings?.debug_mode ?? false,
  },
  about: { labelKey: "sidebar.about", icon: Info, component: AboutSettings },
} as const satisfies Record<string, SectionConfig>;

interface SidebarProps {
  activeSection: SidebarSection;
  onSectionChange: (section: SidebarSection) => void;
}

/** The rail of round buttons down the side. */
export const Sidebar: React.FC<SidebarProps> = ({
  activeSection,
  onSectionChange,
}) => {
  const { t } = useTranslation();
  const { settings } = useSettings();
  const sections = Object.entries(SECTIONS_CONFIG) as [
    SidebarSection,
    SectionConfig,
  ][];

  return (
    <nav className="gum-rail">
      {sections
        .filter(([, { enabled }]) => enabled?.(settings) ?? true)
        .map(([id, { icon: Icon, labelKey }]) => (
          <button
            key={id}
            type="button"
            className={id === "about" ? "mt-auto shrink-0" : "shrink-0"}
            aria-label={t(labelKey)}
            aria-current={id === activeSection ? "page" : undefined}
            title={t(labelKey)}
            onClick={() => onSectionChange(id)}
          >
            <Icon size={20} strokeWidth={1.6} />
          </button>
        ))}
    </nav>
  );
};
