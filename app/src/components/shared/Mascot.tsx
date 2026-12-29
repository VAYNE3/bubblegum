import React from "react";
import { Gum } from "../icons/Gum";

interface MascotProps {
  /** Height in px. */
  size: number;
  /** Wobble once on arrival, or pop when tapped (re-key it to play again). */
  animation?: "wave" | "slap" | null;
}

/** The bubble as onboarding's guide, optionally animated. */
export const Mascot: React.FC<MascotProps> = ({ size, animation = null }) => (
  <span
    style={{ width: size, height: size }}
    className={`relative block origin-[14%_94%] ${animation === "wave" ? "animate-wave" : animation === "slap" ? "animate-slap" : ""}`}
  >
    <Gum size={size} />
  </span>
);
