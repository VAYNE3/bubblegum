import { useEffect, useState } from "react";
import { commands, events, type UpdateStatus } from "@/bindings";

/** Where the app stands with its next version. */
export const useUpdate = (): UpdateStatus => {
  const [status, setStatus] = useState<UpdateStatus>({ state: "idle" });
  useEffect(() => {
    let changed = false;
    const unlisten = events.updateStatus.listen(({ payload }) => {
      changed = true;
      setStatus(payload);
    });
    void commands.getUpdateStatus().then((now) => {
      if (!changed && now) setStatus(now);
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);
  return status;
};
