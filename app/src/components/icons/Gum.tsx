import React from "react";
import gum from "@/assets/brand/gum.webp";

/** The bubble: Bubblegum's mark. Decorative, so it has no name of its own. */
export const Gum: React.FC<{ size?: number; className?: string }> = ({
  size,
  className = "",
}) => (
  <img
    src={gum}
    alt=""
    draggable={false}
    width={size}
    height={size}
    className={`block select-none ${className}`}
  />
);
