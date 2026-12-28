import React from "react";

interface SettingsGroupProps {
  title?: string;
  description?: string;
  children: React.ReactNode;
}

export const SettingsGroup: React.FC<SettingsGroupProps> = ({
  title,
  description,
  children,
}) => {
  return (
    <div className="space-y-2">
      {title && (
        <div className="px-5">
          <h2 className="text-[22px] leading-[1.4] font-light tracking-[-0.02em] rtl:tracking-normal text-text">
            {title}
          </h2>
          {description && (
            <p className="text-[13px] text-ink-2">{description}</p>
          )}
        </div>
      )}
      <div className="bg-background rounded-panel overflow-visible py-1">
        <div className="divide-y divide-line">{children}</div>
      </div>
    </div>
  );
};
