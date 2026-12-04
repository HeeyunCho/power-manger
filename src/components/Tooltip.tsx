import React, { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

interface TooltipProps {
  text: string;
  children: React.ReactNode;
  position?: "top" | "bottom";
}

interface Coords {
  top: number;
  left: number;
  placement: "top" | "bottom";
}

export function Tooltip({ text, children, position = "top" }: TooltipProps) {
  const triggerRef = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState(false);
  const [coords, setCoords] = useState<Coords | null>(null);

  useEffect(() => {
    if (!open || !triggerRef.current) return;

    const updatePosition = () => {
      const el = triggerRef.current;
      if (!el) return;
      const rect = el.getBoundingClientRect();
      const tooltipW = 224;
      const margin = 10;
      const vw = window.innerWidth;

      let left = rect.left + rect.width / 2 - tooltipW / 2;
      left = Math.max(margin, Math.min(left, vw - tooltipW - margin));

      let placement = position;
      if (position === "top" && rect.top < 72) {
        placement = "bottom";
      } else if (position === "bottom" && window.innerHeight - rect.bottom < 72) {
        placement = "top";
      }

      const top = placement === "top" ? rect.top - 8 : rect.bottom + 8;
      setCoords({ top, left, placement });
    };

    updatePosition();
    window.addEventListener("resize", updatePosition);
    return () => window.removeEventListener("resize", updatePosition);
  }, [open, position]);

  return (
    <div
      ref={triggerRef}
      className="inline-flex"
      onMouseEnter={() => setOpen(true)}
      onMouseLeave={() => setOpen(false)}
      onFocus={() => setOpen(true)}
      onBlur={() => setOpen(false)}
    >
      {children}
      {open &&
        coords &&
        createPortal(
          <div
            role="tooltip"
            style={{
              position: "fixed",
              top: coords.top,
              left: coords.left,
              width: 224,
              backgroundColor: "var(--tooltip-bg)",
              borderColor: "var(--tooltip-border)",
              color: "var(--tooltip-text)",
              transform:
                coords.placement === "top" ? "translateY(-100%)" : "none",
            }}
            className="pointer-events-none z-[100] rounded-lg border px-3 py-2 text-[11px] leading-relaxed shadow-lg"
          >
            {text}
          </div>,
          document.body
        )}
    </div>
  );
}
