import React, { useState } from "react";

interface TooltipProps {
  text: string;
  children: React.ReactNode;
  align?: "center" | "left" | "right";
  position?: "top" | "bottom";
}

export function Tooltip({
  text,
  children,
  align = "center",
  position = "top",
}: TooltipProps) {
  const [open, setOpen] = useState(false);

  const alignClass =
    align === "left"
      ? "left-0"
      : align === "right"
        ? "right-0"
        : "left-1/2 -translate-x-1/2";

  const posClass =
    position === "bottom" ? "top-full mt-1.5" : "bottom-full mb-1.5";

  return (
    <div
      className="relative inline-flex"
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
    >
      {children}
      {open && (
        <div
          role="tooltip"
          className={`pointer-events-none absolute z-50 ${posClass} ${alignClass} w-56 rounded-lg border border-slate-200/80 bg-slate-900/95 px-2.5 py-1.5 text-[11px] leading-snug text-slate-100 shadow-lg backdrop-blur-md dark:border-slate-700/80 dark:bg-slate-800/95`}
        >
          {text}
        </div>
      )}
    </div>
  );
}
