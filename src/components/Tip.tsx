import { useRef, useState } from "react";
import { cn } from "../lib/cn";

/**
 * Hover/focus tooltip. Rendered inside the caller's flow with a portalled
 * position, so it never gets clipped by a scroll container.
 */
export function Tip({
  label,
  children,
  side = "right",
  className,
  block = false,
}: {
  label: React.ReactNode;
  children: React.ReactNode;
  side?: "right" | "top" | "bottom";
  className?: string;
  /**
   * Render as a full-width block instead of an inline box. Inline wrappers
   * inside a list flow onto one line, which made sidebar items sit next to
   * each other; a block keeps every row on its own line.
   */
  block?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState({ x: 0, y: 0 });
  const ref = useRef<HTMLSpanElement>(null);

  function show() {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    if (side === "right") setPos({ x: r.right + 8, y: r.top + r.height / 2 });
    else if (side === "top") setPos({ x: r.left + r.width / 2, y: r.top - 8 });
    else setPos({ x: r.left + r.width / 2, y: r.bottom + 8 });
    setOpen(true);
  }

  return (
    <>
      <span
        ref={ref}
        className={cn(block ? "flex w-full" : "inline-flex", className)}
        onMouseEnter={show}
        onMouseLeave={() => setOpen(false)}
        onFocus={show}
        onBlur={() => setOpen(false)}
      >
        {children}
      </span>
      {open && (
        <div
          className="pointer-events-none fixed z-[100] max-w-[260px] rounded-md border border-white/10 bg-ink-750 px-2 py-1.5 text-[10.5px] leading-snug text-mist-200 shadow-[0_8px_24px_rgba(0,0,0,0.55)]"
          style={{
            left: pos.x,
            top: pos.y,
            transform:
              side === "right"
                ? "translateY(-50%)"
                : side === "top"
                ? "translate(-50%, -100%)"
                : "translate(-50%, 0)",
          }}
        >
          {label}
        </div>
      )}
    </>
  );
}

/** Small inline help dot: the question mark next to a label. */
export function InfoDot({ text }: { text: React.ReactNode }) {
  return (
    <Tip label={text}>
      <span className="flex h-3.5 w-3.5 cursor-help items-center justify-center rounded-full border border-white/15 text-[8px] font-bold text-mist-500 transition hover:border-mint-500/50 hover:text-mint-400">
        ?
      </span>
    </Tip>
  );
}
