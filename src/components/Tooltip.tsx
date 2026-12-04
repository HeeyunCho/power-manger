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
    position === "bottom" ? "top-full mt-2" : "bottom-full mb-2";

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
          className={`pointer-events-none absolute z-50 ${posClass} ${alignClass} w-56 rounded-lg border border-slate-700/80 bg-[#0f141d]/96 px-3 py-2 text-[11px] leading-relaxed text-slate-200 shadow-xl backdrop-blur-md`}
        >
          {text}
        </div>
      )}
    </div>
  );
}
