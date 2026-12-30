import { useEffect, useState } from "react";
import { commands, events, type TranslateState } from "@/bindings";
import { useSettings } from "./useSettings";

/** Whether dictations can be translated here, and with what. */
export const useTranslator = (): TranslateState | null => {
  const { settings } = useSettings();
  const [state, setState] = useState<TranslateState | null>(null);
  const provider = settings?.post_process_provider_id;

  useEffect(() => {
    let current = true;
    const load = () =>
      commands.getTranslateState().then((now) => {
        if (current && now) setState(now);
      });
    void load();
    const unlisten = events.localStatus.listen(({ payload }) => {
      setState((was) => (was ? { ...was, local: payload } : was));
    });
    return () => {
      current = false;
      void unlisten.then((stop) => stop());
    };
  }, [
    provider,
    settings?.post_process_models,
    settings?.post_process_api_keys,
  ]);

  return state;
};
