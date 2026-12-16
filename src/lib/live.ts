import { useCallback, useEffect, useRef, useState } from "react";
import { api, type LiveStats } from "../lib/api";

/**
 * Polls live CPU/RAM stats once a second. Pauses automatically while the
 * window is hidden so an idle app does not burn CPU in the background.
 */
export function useLiveStats(enabled = true) {
  const [stats, setStats] = useState<LiveStats | null>(null);
  const [history, setHistory] = useState<number[]>([]);
  const timer = useRef<number | null>(null);

  useEffect(() => {
    if (!enabled) return;
    let alive = true;

    const tick = () => {
      if (document.hidden) return;
      api
        .liveStats()
        .then((s) => {
          if (!alive) return;
          setStats(s);
          setHistory((prev) => {
            const next = [...prev, s.cpu_percent];
            return next.length > 40 ? next.slice(next.length - 40) : next;
          });
        })
        .catch(() => {
          /* sampling is best-effort */
        });
    };

    tick();
    timer.current = window.setInterval(tick, 1200);
    return () => {
      alive = false;
      if (timer.current) window.clearInterval(timer.current);
    };
  }, [enabled]);

  return { stats, history };
}

/** Formats an uptime in seconds as "2 д 4 ч" / "5 ч 12 м". */
export function formatUptime(
  secs: number,
  t: (ru: string, en: string) => string = (ru) => ru
): string {
  if (!secs) return "—";
  const d = Math.floor(secs / 86400);
  const h = Math.floor((secs % 86400) / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (d > 0) return `${d} ${t("д", "d")} ${h} ${t("ч", "h")}`;
  if (h > 0) return `${h} ${t("ч", "h")} ${m} ${t("м", "m")}`;
  return `${m} ${t("м", "m")}`;
}

/** Stable icon loader with an in-memory cache, so switching tabs is free. */
const iconCache = new Map<string, string | null>();

export function useIcon(path: string | null | undefined) {
  const [icon, setIcon] = useState<string | null>(() =>
    path ? iconCache.get(path.toLowerCase()) ?? null : null
  );

  useEffect(() => {
    if (!path) {
      setIcon(null);
      return;
    }
    const key = path.toLowerCase();
    if (iconCache.has(key)) {
      setIcon(iconCache.get(key) ?? null);
      return;
    }
    let alive = true;
    api
      .iconFor(path)
      .then((uri) => {
        iconCache.set(key, uri);
        if (alive) setIcon(uri);
      })
      .catch(() => {
        iconCache.set(key, null);
      });
    return () => {
      alive = false;
    };
  }, [path]);

  return icon;
}

/** Debounced value, used by the search boxes so typing stays smooth. */
export function useDebounced<T>(value: T, delay = 180): T {
  const [out, setOut] = useState(value);
  useEffect(() => {
    const t = window.setTimeout(() => setOut(value), delay);
    return () => window.clearTimeout(t);
  }, [value, delay]);
  return out;
}

/** Clipboard write with a graceful failure path. */
export function useCopy() {
  return useCallback(async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      return false;
    }
  }, []);
}
