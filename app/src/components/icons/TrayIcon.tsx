import idle from "@/assets/brand/tray_idle.png";
import recording from "@/assets/brand/tray_recording.png";
import transcribing from "@/assets/brand/tray_transcribing.png";

type TrayIconState = "idle" | "recording" | "transcribing";

const GLYPHS: Record<TrayIconState, string> = { idle, recording, transcribing };

/** The menu bar icon, in currentColor like a macOS template image. */
const TrayIcon = ({
  state,
  size,
}: {
  state: TrayIconState;
  size: number | string;
}) => {
  const mask = `url("${GLYPHS[state]}") center / contain no-repeat`;
  return (
    <span
      className="block bg-current"
      style={{ width: size, height: size, mask, WebkitMask: mask }}
    />
  );
};

export default TrayIcon;
