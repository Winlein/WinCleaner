import { useEffect, useMemo, useRef, useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Trash2,
  RefreshCw,
  Loader2,
  ShieldAlert,
  CheckCircle2,
  AlertCircle,
  AlertTriangle,
  Recycle,
  HardDrive,
  Lock,
  Sparkles,
  FileText,
} from "lucide-react";
import { api, type JunkItem, type JunkGroup } from "../lib/api";
import { formatBytes } from "../lib/format";
import { cn } from "../lib/cn";
import { Tip, InfoDot } from "./Tip";
import { useT, useLang } from "../lib/i18n";

type DiskFilter = "all" | string;
type KindFilter = "all" | "safe" | "risky" | "locked";

export default function CacheView({
  onTotals,
}: {
  onTotals?: (total: number, count: number) => void;
}) {
  const t = useT();
  const [lang] = useLang();
  const [groups, setGroups] = useState<JunkGroup[]>([]);
  const [loading, setLoading] = useState(false);
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [cleaning, setCleaning] = useState(false);
  const [result, setResult] = useState<string | null>(null);
  const [scanned, setScanned] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [toBin, setToBin] = useState(true);
  const [reporting, setReporting] = useState(false);

  // filters
  const [disk, setDisk] = useState<DiskFilter>("all");
  const [kind, setKind] = useState<KindFilter>("all");
  const [query, setQuery] = useState("");

  // live growth tracking: path -> last measured size
  const [sizes, setSizes] = useState<Record<string, number>>({});
  const [growth, setGrowth] = useState<Record<string, number>>({});
  const [live, setLive] = useState(true);
  const watchers = useRef(0);

  async function scan(options?: { keepSelection?: boolean }) {
    setLoading(true);
    setResult(null);
    try {
      // the backend builds group titles and folder explanations, so it must
      // know the active language
      const g = await api.scanJunk(lang);
      setGroups(g);
      const pre = new Set<string>();
      let total = 0;
      let count = 0;
      g.forEach((grp) =>
        grp.items.forEach((it) => {
          // Safe items are pre-checked; risky ones (system folders, >1 GB
          // app caches) must be picked by hand.
          if (!it.risky) pre.add(it.id);
          total += it.size;
          count++;
        })
      );
      const snap: Record<string, number> = {};
      for (const grp of g) for (const it of grp.items) snap[it.path] = it.size;
      setSizes(snap);
      setGrowth({});
      // A language switch rebuilds the same items with new descriptions; the
      // user's ticks must survive it, so only the pre-check is skipped.
      if (!options?.keepSelection) setSelected(pre);
      setScanned(true);
      onTotals?.(total, count);
    } finally {
      setLoading(false);
    }
  }

  /** Writes a text report and offers to open the folder it landed in. */
  async function saveReport() {
    setReporting(true);
    setResult(null);
    try {
      const path = await api.saveReport();
      setResult(
        t(
          `Отчёт сохранён: ${path}`,
          `Report saved: ${path}`
        )
      );
    } catch (e) {
      setResult(String(e));
    } finally {
      setReporting(false);
    }
  }

  useEffect(() => {
    scan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // A language switch changes titles and explanations produced by the
  // backend, so the list is rebuilt once the language changes. Ticks are kept,
  // because the items themselves are identical.
  const firstLang = useRef(lang);
  useEffect(() => {
    if (firstLang.current === lang) return;
    firstLang.current = lang;
    scan({ keepSelection: true });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lang]);

  // ---- live size sampling -------------------------------------------------
  const selectedPaths = useMemo(() => {
    const out: string[] = [];
    for (const g of groups) for (const it of g.items) out.push(it.path);
    return out;
  }, [groups]);

  useEffect(() => {
    if (!live || selectedPaths.length === 0) return;
    let alive = true;
    const tick = async () => {
      if (document.hidden) return;
      // sample a rotating slice so the UI never stalls on a huge list
      watchers.current = (watchers.current + 1) % 4;
      const slice = selectedPaths.filter((_, i) => i % 4 === watchers.current);
      if (slice.length === 0) return;
      try {
        const now = await api.pathSizes(slice);
        if (!alive) return;
        setSizes((prev) => {
          const next = { ...prev };
          slice.forEach((p, i) => (next[p] = now[i]));
          return next;
        });
        setGrowth((prev) => {
          const next = { ...prev };
          slice.forEach((p, i) => {
            const before = prev[p] ?? now[i];
            next[p] = now[i] - before;
          });
          return next;
        });
      } catch {
        /* sampling is best effort */
      }
    };
    const t = window.setInterval(tick, 3000);
    return () => {
      alive = false;
      window.clearInterval(t);
    };
  }, [live, selectedPaths]);

  // ---- filtering ----------------------------------------------------------
  const allItems = useMemo(() => groups.flatMap((g) => g.items), [groups]);

  const disks = useMemo(() => {
    const set = new Set<string>();
    for (const it of allItems) if (it.drive) set.add(it.drive);
    return Array.from(set).sort();
  }, [allItems]);

  const matches = (it: JunkItem) => {
    if (disk !== "all" && it.drive !== disk) return false;
    if (kind === "safe" && it.risky) return false;
    if (kind === "risky" && !it.risky) return false;
    if (kind === "locked" && !it.locked) return false;
    if (query.trim()) {
      const q = query.trim().toLowerCase();
      if (
        !it.name.toLowerCase().includes(q) &&
        !it.path.toLowerCase().includes(q)
      ) {
        return false;
      }
    }
    return true;
  };

  const visibleGroups = useMemo(
    () =>
      groups
        .map((g) => {
          const items = g.items.filter(matches);
          return {
            ...g,
            items,
            total: items.reduce((a, b) => a + b.size, 0),
          };
        })
        .filter((g) => g.items.length > 0),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [groups, disk, kind, query]
  );

  const info = useMemo(() => {
    let total = 0;
    let count = 0;
    let admin = 0;
    let risky = 0;
    let locked = 0;
    // Count the same set that `clean()` will submit: with a filter active the
    // header must not promise to free more than the action actually touches.
    for (const g of visibleGroups) {
      for (const it of g.items) {
        if (selected.has(it.id)) {
          total += it.size;
          count++;
          if (it.admin) admin++;
          if (it.risky) risky++;
          if (it.locked) locked++;
        }
      }
    }
    const skipped = visibleGroups.reduce(
      (acc, g) =>
        acc +
        g.items.filter((it) => !selected.has(it.id)).reduce((a, b) => a + b.size, 0),
      0
    );
    return { total, count, admin, risky, locked, skipped };
  }, [visibleGroups, selected]);

  function toggleItem(id: string) {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }

  function toggleGroup(g: JunkGroup) {
    setSelected((prev) => {
      const next = new Set(prev);
      const allIn = g.items.every((it) => next.has(it.id));
      g.items.forEach((it) => (allIn ? next.delete(it.id) : next.add(it.id)));
      return next;
    });
  }

  async function clean() {
    setConfirming(false);
    setCleaning(true);
    setResult(null);
    try {
      // Only what the user can actually see: a disk or search filter must not
      // let a tick on D: ride along while C: is on screen.
      const paths: string[] = [];
      for (const g of visibleGroups) {
        for (const it of g.items) {
          if (selected.has(it.id)) paths.push(it.path);
        }
      }
      if (paths.length === 0) {
        setCleaning(false);
        return;
      }
      const res = await api.deleteJunk(paths, !toBin);
      const parts = [
        t(
          `Освобождено ${formatBytes(res.freed)}`,
          `Freed ${formatBytes(res.freed)}`
        ),
        t(
          `${res.removed} из ${paths.length}`,
          `${res.removed} of ${paths.length}`
        ),
      ];
      if (res.requeued > 0) {
        parts.push(
          t(
            `${res.requeued} занято программами — закройте их и повторите`,
            `${res.requeued} in use by programs — close them and retry`
          )
        );
      }
      if (res.refused > 0) {
        parts.push(
          t(
            `${res.refused} пропущено защитой — системные пути и папки программ не удаляются`,
            `${res.refused} blocked by safety checks — system paths and program folders are never deleted`
          )
        );
      }
      if (res.no_bin > 0) {
        // A separate line: the cure is different from a blocked path — either
        // turn off the recycle-bin option or clean that disk another way.
        parts.push(
          t(
            `${res.no_bin} не удалено: на этом диске нет корзины, а вы выбрали «В корзину». Снимите галочку или выберите другой диск`,
            `${res.no_bin} not deleted: this drive has no Recycle Bin but you chose "to Recycle Bin". Untick it or pick another disk`
          )
        );
      }
      if (res.partial > 0) {
        parts.push(
          t(
            `${res.partial} удалено не полностью — часть файлов держат запущенные программы, они останутся в списке`,
            `${res.partial} partly deleted — running programs hold some files, so they stay in the list`
          )
        );
      }
      setResult(parts.join(" · "));
      await scan();
    } finally {
      setCleaning(false);
    }
  }

  const riskySelected = groups
    .flatMap((g) => g.items.filter((it) => selected.has(it.id) && it.risky))
    .sort((a, b) => b.size - a.size);

  return (
    <div className="flex h-full min-h-0 flex-col">
      {/* ---------- header ---------- */}
      <div className="flex flex-wrap items-center justify-between gap-2 pb-2.5">
        <div>
          <h2 className="flex items-center gap-1.5 text-[14px] font-semibold text-mist-100">
            {t("Кеши и мусор", "Caches and junk")}
            <InfoDot
              text={t(
                "Сканируются все локальные диски. Свежие файлы Temp (моложе 2 дней) не трогаются — их держат установщики и запущенные программы.",
                "Every local disk is scanned. Fresh Temp files (younger than 2 days) are left alone — installers and running programs keep them."
              )}
            />
          </h2>
          <p className="text-[10.5px] text-mist-400">
            {info.count} {t("отмечено", "selected")} · {formatBytes(info.total)}
            {info.skipped > 0 && (
              <span className="text-mist-500">
                {" "}
                · {formatBytes(info.skipped)} {t("пропускается", "skipped")}
              </span>
            )}
            {info.risky > 0 && (
              <span className="text-amber-500">
                {" "}
                · {info.risky} {t("крупных вручную", "large by hand")}
              </span>
            )}
            {info.locked > 0 && (
              <span className="text-rose-400">
                {" "}
                · {info.locked} {t("занято", "in use")}
              </span>
            )}
          </p>
        </div>
        <div className="flex items-center gap-1.5">
          <Tip
            label={t(
              "Размеры обновляются каждые 3 секунды. Рост показывает, сколько добавилось с прошлого замера.",
              "Sizes refresh every 3 seconds. The growth figure shows how much was added since the previous sample."
            )}
          >
            <button
              onClick={() => setLive((v) => !v)}
              className={cn(
                "flex items-center gap-1.5 rounded-lg border px-2 py-1.5 text-[11px] font-medium transition",
                live
                  ? "border-mint-500/30 bg-mint-500/[0.08] text-mint-400"
                  : "border-white/[0.08] bg-ink-800/70 text-mist-500"
              )}
            >
              <span
                className={cn(
                  "h-1.5 w-1.5 rounded-full",
                  live ? "animate-pulse bg-mint-400" : "bg-ink-600"
                )}
              />
              {live
                ? t("в реальном времени", "live")
                : t("статистика", "snapshot")}
            </button>
          </Tip>
          <Tip
            label={t(
              "Сохраняет текстовый отчёт: диски, найденный мусор, изменения настроек. Ничего не удаляет.",
              "Saves a text report: disks, found junk, setting changes. Deletes nothing."
            )}
          >
            <button
              onClick={saveReport}
              disabled={reporting}
              className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-ink-800/70 px-2.5 py-1.5 text-[11px] font-medium text-mist-300 transition hover:border-white/15 hover:text-mist-100 disabled:opacity-50"
            >
              {reporting ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <FileText size={12} />
              )}
              {t("Отчёт", "Report")}
            </button>
          </Tip>
          <button
            onClick={() => scan()}
            disabled={loading}
            className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-ink-800/70 px-2.5 py-1.5 text-[11px] font-medium text-mist-300 transition hover:border-white/15 hover:text-mist-100 disabled:opacity-50"
          >
            {loading ? (
              <Loader2 size={12} className="animate-spin" />
            ) : (
              <RefreshCw size={12} />
            )}
            {t("Обновить", "Refresh")}
          </button>
          <button
            onClick={() => setConfirming(true)}
            disabled={cleaning || info.count === 0}
            className="flex items-center gap-1.5 rounded-lg bg-mint-500 px-3 py-1.5 text-[11px] font-semibold text-white transition hover:bg-mint-400 disabled:cursor-not-allowed disabled:opacity-40"
          >
            {cleaning ? (
              <Loader2 size={12} className="animate-spin" />
            ) : (
              <Trash2 size={12} />
            )}
            {t("Очистить", "Clean")}
          </button>
        </div>
      </div>

      {/* ---------- filter bar ---------- */}
      <div className="mb-2 flex flex-wrap items-center gap-1.5">
        <div className="flex items-center rounded-lg border border-white/[0.07] bg-ink-850/70 p-0.5">
          <FilterChip
            active={disk === "all"}
            onClick={() => setDisk("all")}
            icon={<Sparkles size={10} />}
            label={t("Все диски", "All disks")}
          />
          {disks.map((d) => (
            <FilterChip
              key={d}
              active={disk === d}
              onClick={() => setDisk(d)}
              icon={<HardDrive size={10} />}
              label={d}
            />
          ))}
        </div>

        <div className="flex items-center rounded-lg border border-white/[0.07] bg-ink-850/70 p-0.5">
          <FilterChip
            active={kind === "all"}
            onClick={() => setKind("all")}
            label={t("Всё", "All")}
          />
          <FilterChip
            active={kind === "safe"}
            onClick={() => setKind("safe")}
            label={t("Безопасное", "Safe")}
          />
          <FilterChip
            active={kind === "risky"}
            onClick={() => setKind("risky")}
            label={t("Крупное", "Large")}
          />
          <FilterChip
            active={kind === "locked"}
            onClick={() => setKind("locked")}
            label={t("Занято", "In use")}
          />
        </div>

        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("Поиск по названию или пути…", "Search by name or path…")}
          className="no-drag min-w-0 flex-1 rounded-lg border border-white/[0.07] bg-ink-850/70 px-2.5 py-[6px] text-[11px] text-mist-200 outline-none placeholder:text-mist-500 focus:border-mint-500/40"
        />

        {(disk !== "all" || kind !== "all" || query) && (
          <button
            onClick={() => {
              setDisk("all");
              setKind("all");
              setQuery("");
            }}
            className="rounded-lg px-2 py-1 text-[10.5px] text-mist-500 transition hover:text-mist-200"
          >
            {t("сбросить", "reset")}
          </button>
        )}
      </div>

      {result && (
        <div className="mb-2 flex items-start gap-2 rounded-lg border border-mint-500/20 bg-mint-500/[0.07] px-3 py-2 text-[11px] text-mint-400">
          <CheckCircle2 size={12} className="mt-[1px] shrink-0" />
          <span>{result}</span>
        </div>
      )}

      {loading && !scanned ? (
        <div className="flex flex-1 items-center justify-center">
          <div className="flex flex-col items-center gap-3 text-mist-400">
            <Loader2 size={20} className="animate-spin text-mint-400" />
            <span className="text-[11.5px]">
              {t("Сканирую кеши...", "Scanning caches…")}
            </span>
          </div>
        </div>
      ) : visibleGroups.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-2 text-mist-400">
          <CheckCircle2 size={22} className="text-mint-400" />
          <span className="text-[12px]">
            {groups.length === 0
              ? t("Мусор не найден — система чистая", "No junk found — the system is clean")
              : t("Ничего не подходит под фильтр", "Nothing matches the filter")}
          </span>
        </div>
      ) : (
        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          {visibleGroups.map((g) => {
            const isOpen = expanded[g.id];
            const allOn = g.items.every((it) => selected.has(it.id));
            const someOn = g.items.some((it) => selected.has(it.id));
            return (
              <div
                key={g.id}
                className="overflow-hidden rounded-lg border border-white/[0.05] bg-ink-850/40 transition hover:border-white/[0.08]"
              >
                <div className="flex items-center gap-2.5 px-2.5 py-[7px]">
                  <button
                    onClick={() => toggleGroup(g)}
                    title={
                      allOn
                        ? t("Снять группу", "Uncheck group")
                        : t("Отметить группу", "Check group")
                    }
                    className={cn(
                      "flex h-[15px] w-[15px] shrink-0 items-center justify-center rounded-[4px] border transition",
                      allOn
                        ? "border-mint-500 bg-mint-500 text-ink-950"
                        : someOn
                        ? "border-mint-500/60 bg-mint-500/30 text-mint-400"
                        : "border-white/20 bg-transparent"
                    )}
                  >
                    {(allOn || someOn) && (
                      <CheckCircle2 size={10} strokeWidth={3} />
                    )}
                  </button>
                  <button
                    onClick={() => setExpanded((p) => ({ ...p, [g.id]: !p[g.id] }))}
                    className="flex flex-1 items-center gap-1.5 text-left"
                  >
                    {isOpen ? (
                      <ChevronDown size={13} className="text-mist-400" />
                    ) : (
                      <ChevronRight size={13} className="text-mist-500" />
                    )}
                    <span className="text-[12px] font-medium text-mist-100">
                      {g.name}
                    </span>
                    <span className="rounded bg-ink-800 px-1.5 py-[1px] text-[9.5px] text-mist-500">
                      {g.items.length}
                    </span>
                    {g.risky && (
                      <Tip
                        label={t(
                          "В группе есть крупные папки — их нужно отмечать вручную",
                          "This group contains large folders — tick them by hand"
                        )}
                      >
                        <ShieldAlert size={10} className="text-amber-500/80" />
                      </Tip>
                    )}
                    <span className="tabular ml-auto text-[12px] font-semibold text-mint-400">
                      {formatBytes(g.total)}
                    </span>
                  </button>
                </div>
                {isOpen && (
                  <div className="border-t border-white/[0.04] bg-ink-900/30 px-2.5 py-1.5">
                    <p className="mb-1.5 text-[10px] text-mist-500">{g.hint}</p>
                    <div className="space-y-0.5">
                      {g.items.map((it) => {
                        const on = selected.has(it.id);
                        const now = sizes[it.path] ?? it.size;
                        const delta = growth[it.path] ?? 0;
                        return (
                          <div
                            key={it.id}
                            className="flex items-center gap-2 rounded px-1.5 py-1 hover:bg-white/[0.025]"
                          >
                            <button
                              onClick={() => toggleItem(it.id)}
                              className={cn(
                                "flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-[4px] border transition",
                                on
                                  ? it.risky
                                    ? "border-amber-500 bg-amber-500 text-ink-950"
                                    : "border-mint-500 bg-mint-500 text-ink-950"
                                  : "border-white/15"
                              )}
                            >
                              {on && <CheckCircle2 size={9} strokeWidth={3} />}
                            </button>

                            {/* the whole row opens the folder — preview is free */}
                            <button
                              onClick={() => api.openFolder(it.path)}
                              title={`${t("Открыть в проводнике", "Open in Explorer")}:\n${it.path}`}
                              className="group flex min-w-0 flex-1 items-center gap-1.5 text-left"
                            >
                              <span className="shrink-0 truncate text-[11px] text-mist-300 group-hover:text-mist-100 group-hover:underline">
                                {it.name}
                              </span>
                              <Tip label={it.desc}>
                                <span className="shrink-0 text-[9px] text-mint-400/70 transition group-hover:text-mint-400">
                                  {t("что это?", "what is it?")}
                                </span>
                              </Tip>
                              <span className="min-w-0 truncate text-[9px] text-mist-500/80">
                                {it.desc.split(".")[0]}.
                              </span>
                              {it.locked && (
                                <Tip
                                  label={t(
                                    "Файл занят запущенной программой. Закройте её — иначе папка останется.",
                                    "A running program holds this file. Close it, otherwise the folder stays."
                                  )}
                                >
                                  <Lock size={9} className="shrink-0 text-rose-400" />
                                </Tip>
                              )}
                              {it.risky && (
                                <Tip
                                  label={
                                    it.admin
                                      ? t(
                                          "Системная папка — для удаления нужны права администратора.",
                                          "System folder — administrator rights are required to delete it."
                                        )
                                      : t(
                                          "Крупный кеш: проверьте содержимое перед удалением.",
                                          "Large cache: check the contents before deleting."
                                        )
                                  }
                                >
                                  <AlertCircle
                                    size={9}
                                    className="shrink-0 text-amber-500/80"
                                  />
                                </Tip>
                              )}
                            </button>

                            {delta > 0 && (
                              <Tip
                                label={t(
                                  "Столько добавилось с прошлого замера",
                                  "This much was added since the previous sample"
                                )}
                              >
                                <span className="tabular shrink-0 text-[9.5px] text-amber-500">
                                  +{formatBytes(delta)}
                                </span>
                              </Tip>
                            )}

                            <span className="tabular w-14 shrink-0 text-right text-[10.5px] text-mist-400">
                              {formatBytes(now)}
                            </span>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* ---------- confirmation ---------- */}
      {confirming && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-[2px]">
          <div className="animate-rise w-[460px] rounded-xl border border-white/10 bg-ink-850 shadow-[0_20px_60px_-10px_rgba(0,0,0,0.75)]">
            <div className="flex items-center gap-2 border-b border-white/[0.06] px-4 py-3 text-[13.5px] font-semibold text-mist-100">
              <Trash2 size={15} className="text-mint-400" />
              {t("Удалить отмеченное?", "Delete the selected items?")}
            </div>
            <div className="space-y-2 px-4 py-3">
              <div className="tabular text-[12px] text-mist-300">
                {info.count} {t("папок и файлов", "folders and files")} ·{" "}
                {formatBytes(info.total)}
              </div>

              {riskySelected.length > 0 && (
                <div className="rounded-lg border border-amber-500/20 bg-amber-500/[0.07] px-2.5 py-2">
                  <div className="flex items-center gap-1.5 text-[10.5px] font-medium text-amber-500">
                    <AlertTriangle size={11} />
                    {t("Вручную отмечено крупное", "Large items ticked by hand")}
                  </div>
                  <ul className="mt-1 max-h-24 space-y-0.5 overflow-y-auto text-[10px] text-mist-400">
                    {riskySelected.slice(0, 8).map((i) => (
                      <li key={i.id} className="truncate">
                        · {i.name} — {formatBytes(i.size)}
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              <button
                onClick={() => setToBin((v) => !v)}
                className={cn(
                  "flex w-full items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition",
                  toBin
                    ? "border-mint-500/25 bg-mint-500/[0.06]"
                    : "border-white/[0.07] bg-ink-800/50"
                )}
              >
                <Recycle
                  size={13}
                  className={toBin ? "text-mint-400" : "text-mist-500"}
                />
                <div className="flex-1">
                  <div className="text-[11px] font-medium text-mist-200">
                    {t("В корзину (можно восстановить)", "To Recycle Bin (restorable)")}
                  </div>
                  <div className="text-[9.5px] text-mist-500">
                    {toBin
                      ? t(
                          "файлы останутся в корзине до очистки",
                          "files stay in the bin until you empty it"
                        )
                      : t(
                          "удаление мимо корзины — быстрее, но необратимо",
                          "skipping the bin is faster but permanent"
                        )}
                  </div>
                </div>
                <span
                  className={cn(
                    "h-3.5 w-3.5 rounded-full border",
                    toBin
                      ? "border-mint-500 bg-mint-500"
                      : "border-white/25 bg-transparent"
                  )}
                />
              </button>
            </div>
            <div className="flex justify-end gap-2 border-t border-white/[0.06] px-4 py-2.5">
              <button
                onClick={() => setConfirming(false)}
                className="rounded-md border border-white/[0.08] px-3 py-1.5 text-[11.5px] text-mist-400 transition hover:text-mist-100"
              >
                {t("Отмена", "Cancel")}
              </button>
              <button
                onClick={clean}
                className="rounded-md bg-mint-500 px-3.5 py-1.5 text-[11.5px] font-semibold text-white transition hover:bg-mint-400"
              >
                {t("Удалить", "Delete")} {formatBytes(info.total)}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

function FilterChip({
  active,
  onClick,
  label,
  icon,
}: {
  active: boolean;
  onClick: () => void;
  label: string;
  icon?: React.ReactNode;
}) {
  return (
    <button
      onClick={onClick}
      className={cn(
        "flex items-center gap-1 rounded-md px-2 py-[3px] text-[10.5px] font-medium transition",
        active
          ? "bg-ink-750 text-mist-100"
          : "text-mist-500 hover:text-mist-300"
      )}
    >
      {icon}
      {label}
    </button>
  );
}
