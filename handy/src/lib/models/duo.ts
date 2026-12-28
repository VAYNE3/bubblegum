import { useState } from "react";
import type { ModelInfo } from "@/bindings";
import { useModelStore } from "@/stores/modelStore";

/** Bubblegum's own Persian and English model; see `managers/model.rs`. */
export const DUO_MODEL_ID = "bubblegum-duo";
/** The catalog model it hands English to once that's downloaded. */
const ENGLISH_MODEL_PREFIX = "handy-computer/parakeet-unified-en-0.6b";

/** Whether Bubblegum's own model covers everything the person speaks. */
export const duoCovers = (languages: string[]) =>
  languages.length > 0 && languages.every((l) => l === "fa" || l === "en");

export const useEnglishModel = () => {
  const [failed, setFailed] = useState(false);
  const model: ModelInfo | undefined = useModelStore((s) =>
    s.models.find((m) => m.id.startsWith(ENGLISH_MODEL_PREFIX)),
  );
  const id = model?.id ?? "";
  const downloading = useModelStore((s) => id in s.downloadingModels);
  const progress = useModelStore((s) => s.downloadProgress[id]);
  const start = useModelStore((s) => s.downloadModel);

  return {
    model,
    failed,
    /** Null when it isn't being downloaded. */
    percent: downloading ? Math.floor(progress?.percentage ?? 0) : null,
    download: async () => {
      setFailed(false);
      const ok = await start(id);
      setFailed(!ok);
    },
  };
};
