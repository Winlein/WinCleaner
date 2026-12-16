import { useEffect, useMemo, useState } from "react";
import {
  Gauge,
  Loader2,
  RefreshCw,
  CheckCircle2,
  AlertTriangle,
  RotateCcw,
  Zap,
  ChevronDown,
  ShieldAlert,
  Cpu,
  Gamepad2,
  Wifi,
  MonitorPlay,
  History,
  Mouse,
  ShieldCheck,
} from "lucide-react";
import { api, type TweakState, type JournalGroup } from "../lib/api";
import { cn } from "../lib/cn";
import { useT, useLang } from "../lib/i18n";
import { Tip } from "./Tip";
import { TWEAKS_EN, TWEAK_CATEGORY_EN, localizeTweakDetail } from "../lib/en-text";

const CATEGORY_ICON: Record<string, typeof Gauge> = {
  Питание: Cpu,
  Графика: MonitorPlay,
  Система: Gauge,
  Сеть: Wifi,
  Игры: Gamepad2,
  Периферия: Mouse,
  "Windows 11": Zap,
  // the English names, otherwise every category falls back to one icon
  Power: Cpu,
  Graphics: MonitorPlay,
  System: Gauge,
  Network: Wifi,
  Games: Gamepad2,
  Peripherals: Mouse,
};

export default function OptimizeView({
  elevated,
  onElevate,
}: {
  elevated: boolean | null;
  onElevate: () => void;
}) {
  const tt = useT();
  const [lang] = useLang();
  const [tweaks, setTweaks] = useState<TweakState[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [message, setMessage] = useState<{ text: string; ok: boolean } | null>(null);
  const [journal, setJournal] = useState(0);
  const [open, setOpen] = useState<Record<string, boolean>>({});
  const [reverting, setReverting] = useState(false);
  const [backingUp, setBackingUp] = useState(false);
  const [backupAvailable, setBackupAvailable] = useState<boolean | null>(null);
  const [backupDone, setBackupDone] = useState(false);
  // "Undo what I choose" dialog
  const [revertOpen, setRevertOpen] = useState(false);
  const [groups, setGroups] = useState<JournalGroup[]>([]);
  const [picked, setPicked] = useState<Set<string>>(new Set());

  async function load() {
    setLoading(true);
    try {
      const [list, j] = await Promise.all([
        api.tweaks(),
        api.journalSize().catch(() => 0),
      ]);
      setTweaks(list);
      setJournal(j);
    } catch (e) {
      setMessage({ text: String(e), ok: false });
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
    // Ask once whether System Restore is usable, so the button can explain a
    // disabled feature instead of failing only after the click.
    api
      .restorePointAvailable()
      .then(setBackupAvailable)
      .catch(() => setBackupAvailable(false));
  }, []);

  async function makeBackup() {
    setBackingUp(true);
    setMessage(null);
    try {
      const stamp = new Date().toLocaleString(lang === "ru" ? "ru-RU" : "en-US");
      await api.createRestorePoint(`WinCleaner — перед оптимизацией (${stamp})`);
      setBackupDone(true);
      setMessage({
        text: tt(
          "Точка восстановления создана. Теперь можно применять твики — при необходимости систему можно вернуть к этому состоянию в «Восстановлении системы» Windows.",
          "Restore point created. You can apply tweaks now — Windows System Restore can return the PC to this state."
        ),
        ok: true,
      });
    } catch (e) {
      setMessage({ text: String(e), ok: false });
    } finally {
      setBackingUp(false);
    }
  }

  async function apply(tw: TweakState) {
    setBusy(tw.id);
    setMessage(null);
    try {
      await api.applyTweak(tw.id);
      setMessage({
        text: tt(`«${tw.title}» применено`, `“${tw.title}” applied`),
        ok: true,
      });
      await load();
    } catch (e) {
      setMessage({ text: String(e), ok: false });
    } finally {
      setBusy(null);
    }
  }

  async function revert() {
    setReverting(true);
    setMessage(null);
    try {
      const n = await api.revertTweaks();
      setMessage({
        text: tt(`Откатено изменений: ${n}`, `Reverted changes: ${n}`),
        ok: true,
      });
      await load();
    } catch (e) {
      setMessage({ text: String(e), ok: false });
    } finally {
      setReverting(false);
    }
  }

  /** Opens the picker: the journal regrouped per tweak, all ticked at first. */
  async function openRevert() {
    setRevertOpen(true);
    setPicked(new Set());
    try {
      const list = await api.journalGroups();
      setGroups(list);
      setPicked(new Set(list.map((g) => g.id)));
    } catch (e) {
      setMessage({ text: String(e), ok: false });
      setRevertOpen(false);
    }
  }

  async function revertPicked() {
    const ids = [...picked];
    if (ids.length === 0) return;
    setReverting(true);
    setMessage(null);
    try {
      const n = await api.revertTweaksSelected(ids);
      setMessage({
        text: tt(`Откатено изменений: ${n}`, `Reverted changes: ${n}`),
        ok: true,
      });
      setRevertOpen(false);
      await load();
    } catch (e) {
      setMessage({ text: String(e), ok: false });
    } finally {
      setReverting(false);
    }
  }

  /** Human title for a tweak id, in the active language. */
  function titleFor(id: string): string {
    const found = tweaks.find((t) => t.id === id);
    if (found) return twText(found).title;
    const en = TWEAKS_EN[id];
    return lang === "en" && en ? en.title : id;
  }

  const byCategory = useMemo(() => {
    const map = new Map<string, TweakState[]>();
    for (const t of tweaks) {
      // English grouping uses the translated category name
      const key = lang === "en" ? TWEAK_CATEGORY_EN[t.category] ?? t.category : t.category;
      if (!map.has(key)) map.set(key, []);
      map.get(key)!.push(t);
    }
    return [...map.entries()];
  }, [tweaks, lang]);

  /** Tweak title / why / gain / status in the active language. */
  function twText(tw: TweakState) {
    if (lang !== "en") {
      return {
        title: tw.title,
        why: tw.why,
        gain: tw.gain,
        detail: tw.detail,
      };
    }
    const en = TWEAKS_EN[tw.id];
    return {
      title: en?.title ?? tw.title,
      why: en?.why ?? tw.why,
      gain: en?.gain ?? tw.gain,
      detail: localizeTweakDetail(tw.detail, lang),
    };
  }

  const stats = useMemo(() => {
    const todo = tweaks.filter((t) => t.state === "todo").length;
    const ok = tweaks.filter((t) => t.state === "ok").length;
    return { todo, ok };
  }, [tweaks]);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-center justify-between pb-3">
        <div>
          <h2 className="text-[14px] font-semibold text-mist-100">
            {tt("Оптимизация", "Optimization")}
          </h2>
          <p className="text-[10.5px] text-mist-400">
            {stats.todo} {tt("можно улучшить", "can be improved")} · {stats.ok}{" "}
            {tt("уже оптимально", "already optimal")}
            {journal > 0 && (
              <span className="text-iris-400">
                {" "}
                · {journal} {tt("изменений в журнале", "changes in the journal")}
              </span>
            )}
          </p>
        </div>
        <div className="flex items-center gap-1.5">
          {/* Deliberately first and filled: a backup must be obvious *before*
              the user starts flipping tweaks, not buried in a menu. */}
          <Tip
            side="top"
            label={
              backupAvailable === false
                ? tt(
                    "Защита системы выключена — Windows не может создать точку. Включите её в свойствах системы.",
                    "System Restore is off — Windows cannot create a point. Enable it in System Properties."
                  )
                : tt(
                    "Создаёт точку восстановления Windows. К ней можно вернуться через «Восстановление системы», даже если что-то пойдёт не так.",
                    "Creates a Windows restore point. You can return to it via System Restore if something goes wrong."
                  )
            }
          >
            <button
              onClick={makeBackup}
              disabled={backingUp || backupAvailable === false}
              className={cn(
                "flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-[11px] font-semibold transition disabled:opacity-50",
                backupDone
                  ? "border-mint-500/40 bg-mint-500/[0.12] text-mint-400"
                  : "border-mint-500/50 bg-mint-500 text-ink-950 hover:bg-mint-400"
              )}
            >
              {backingUp ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <ShieldCheck size={12} />
              )}
              {backingUp
                ? tt("Создаю точку…", "Creating…")
                : backupDone
                ? tt("Точка создана", "Restore point ready")
                : tt("Создать точку восстановления", "Create restore point")}
            </button>
          </Tip>
          <button
            onClick={load}
            disabled={loading}
            className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-ink-800/70 px-2.5 py-1.5 text-[11px] font-medium text-mist-300 transition hover:border-white/15 hover:text-mist-100 disabled:opacity-50"
          >
            {loading ? <Loader2 size={12} className="animate-spin" /> : <RefreshCw size={12} />}
            {tt("Проверить", "Check")}
          </button>
          {journal > 0 && (
            <button
              onClick={openRevert}
              disabled={reverting}
              className="flex items-center gap-1.5 rounded-lg border border-iris-500/30 bg-iris-500/[0.08] px-2.5 py-1.5 text-[11px] font-medium text-iris-400 transition hover:bg-iris-500/[0.15] disabled:opacity-50"
            >
              {reverting ? (
                <Loader2 size={12} className="animate-spin" />
              ) : (
                <RotateCcw size={12} />
              )}
              {tt("Откатить…", "Undo…")}
            </button>
          )}
        </div>
      </div>

      {message && (
        <div
          className={cn(
            "mb-2 flex items-start gap-2 rounded-lg border px-3 py-2 text-[11px]",
            message.ok
              ? "border-mint-500/20 bg-mint-500/[0.07] text-mint-400"
              : "border-rose-500/20 bg-rose-500/[0.07] text-rose-400"
          )}
        >
          {message.ok ? (
            <CheckCircle2 size={12} className="mt-[1px] shrink-0" />
          ) : (
            <AlertTriangle size={12} className="mt-[1px] shrink-0" />
          )}
          <span className="break-all">{message.text}</span>
        </div>
      )}

      {revertOpen && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 backdrop-blur-[2px]">
          <div className="animate-rise w-[460px] rounded-xl border border-white/10 bg-ink-850 p-4 shadow-[0_20px_60px_-10px_rgba(0,0,0,0.75)]">
            <div className="flex items-center gap-2 text-[13.5px] font-semibold text-mist-100">
              <History size={15} className="text-iris-400" />
              {tt("Что откатить?", "What to undo?")}
            </div>
            <p className="mt-1.5 text-[11px] leading-relaxed text-mist-400">
              {tt(
                "Отметьте твики, которые нужно вернуть к прежним значениям. Остальные останутся как есть.",
                "Tick the tweaks you want restored to their previous values. The rest stay as they are."
              )}
            </p>

            <div className="mt-2.5 flex items-center justify-between rounded-lg border border-white/[0.06] bg-ink-900/60 px-2.5 py-1.5">
              <button
                onClick={() =>
                  setPicked(
                    picked.size === groups.length
                      ? new Set()
                      : new Set(groups.map((g) => g.id))
                  )
                }
                className="text-[10.5px] font-medium text-mint-400 transition hover:text-mint-300"
              >
                {picked.size === groups.length
                  ? tt("Снять все", "Clear all")
                  : tt("Выбрать все", "Select all")}
              </button>
              <span className="text-[10px] text-mist-500">
                {picked.size} / {groups.length}
              </span>
            </div>

            <div className="mt-2 max-h-[260px] space-y-1 overflow-y-auto pr-1">
              {groups.map((g) => {
                const on = picked.has(g.id);
                const when = Number(g.time) > 0
                  ? new Date(Number(g.time) * 1000).toLocaleString(
                      lang === "ru" ? "ru-RU" : "en-US",
                      { day: "2-digit", month: "2-digit", hour: "2-digit", minute: "2-digit" }
                    )
                  : "";
                return (
                  <button
                    key={g.id}
                    onClick={() => {
                      const next = new Set(picked);
                      if (on) next.delete(g.id);
                      else next.add(g.id);
                      setPicked(next);
                    }}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition",
                      on
                        ? "border-iris-500/30 bg-iris-500/[0.07]"
                        : "border-white/[0.06] bg-ink-900/40 hover:border-white/10"
                    )}
                  >
                    <span
                      className={cn(
                        "flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-[4px] border transition",
                        on
                          ? "border-mint-500 bg-mint-500 text-ink-950"
                          : "border-white/25"
                      )}
                    >
                      {on && <CheckCircle2 size={9} strokeWidth={3} />}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[11.5px] font-medium text-mist-200">
                        {titleFor(g.id)}
                      </span>
                      <span className="block text-[9.5px] text-mist-500">
                        {g.count} {tt("знач.", "values")}
                        {when && ` · ${when}`}
                      </span>
                    </span>
                  </button>
                );
              })}
            </div>

            <div className="mt-3 flex items-center justify-between gap-2">
              <button
                onClick={() => {
                  setRevertOpen(false);
                  revert();
                }}
                disabled={reverting}
                className="text-[10.5px] text-mist-500 underline decoration-dotted transition hover:text-rose-400 disabled:opacity-50"
              >
                {tt("Откатить всё", "Undo everything")}
              </button>
              <div className="flex gap-2">
                <button
                  onClick={() => setRevertOpen(false)}
                  className="rounded-md border border-white/[0.08] px-3 py-1.5 text-[11.5px] text-mist-400 transition hover:text-mist-100"
                >
                  {tt("Отмена", "Cancel")}
                </button>
                <button
                  onClick={revertPicked}
                  disabled={reverting || picked.size === 0}
                  className="flex items-center gap-1.5 rounded-md bg-iris-500/90 px-3 py-1.5 text-[11.5px] font-semibold text-white transition hover:bg-iris-500 disabled:opacity-50"
                >
                  {reverting && <Loader2 size={11} className="animate-spin" />}
                  {tt("Откатить выбранное", "Undo selected")}
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {elevated === false && (
        <button
          onClick={onElevate}
          className="mb-2 flex items-center gap-2 rounded-lg border border-amber-500/25 bg-amber-500/[0.07] px-3 py-2 text-left text-[11px] text-amber-500 transition hover:bg-amber-500/[0.12]"
        >
          <ShieldAlert size={13} className="shrink-0" />
          {tt(
            "Для системных твиков нужны права администратора — нажмите, чтобы запросить",
            "System tweaks need administrator rights — click to request them"
          )}
        </button>
      )}

      {loading ? (
        <div className="flex flex-1 items-center justify-center">
          <Loader2 size={20} className="animate-spin text-mint-400" />
        </div>
      ) : (
        <div className="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
          {byCategory.map(([cat, items]) => {
            const Icon = CATEGORY_ICON[cat] ?? Gauge;
            return (
              <div key={cat}>
                <div className="mb-1 flex items-center gap-1.5 px-1 text-[9.5px] uppercase tracking-[0.13em] text-mist-500">
                  <Icon size={10} />
                  {cat}
                </div>
                <div className="space-y-1">
                  {items.map((tw) => {
                    const isOpen = open[tw.id];
                    const done = tw.state === "ok";
                    const tx = twText(tw);
                    return (
                      <div
                        key={tw.id}
                        className={cn(
                          "overflow-hidden rounded-lg border transition",
                          done
                            ? "border-mint-500/10 bg-mint-500/[0.03]"
                            : "border-white/[0.05] bg-ink-850/40 hover:border-white/[0.09]"
                        )}
                      >
                        <div className="flex items-center gap-2 px-2.5 py-[7px]">
                          <span
                            className={cn(
                              "flex h-4 w-4 shrink-0 items-center justify-center rounded-full text-[9px]",
                              done
                                ? "bg-mint-500/20 text-mint-400"
                                : "bg-ink-750 text-mist-500"
                            )}
                          >
                            {done ? <CheckCircle2 size={10} strokeWidth={3} /> : "•"}
                          </span>
                          <button
                            onClick={() =>
                              setOpen((p) => ({ ...p, [tw.id]: !p[tw.id] }))
                            }
                            className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
                          >
                            <span className="truncate text-[11.5px] font-medium text-mist-100">
                              {tx.title}
                            </span>
                            {tw.risk === "medium" && (
                              <span className="shrink-0 rounded bg-amber-500/10 px-1 py-[1px] text-[8.5px] text-amber-500/90">
                                {tt("ср. риск", "medium risk")}
                              </span>
                            )}
                            {tw.reboot && (
                              <span className="shrink-0 rounded bg-ink-750 px-1 py-[1px] text-[8.5px] text-mist-500">
                                {tt("ребут", "reboot")}
                              </span>
                            )}
                            <ChevronDown
                              size={11}
                              className={cn(
                                "ml-auto shrink-0 text-mist-500 transition",
                                isOpen && "rotate-180"
                              )}
                            />
                          </button>
                          {!done && (
                            <button
                              onClick={() => apply(tw)}
                              disabled={busy === tw.id}
                              className="shrink-0 rounded-md bg-mint-500/15 px-2 py-1 text-[10.5px] font-medium text-mint-400 transition hover:bg-mint-500/25 disabled:opacity-50"
                            >
                              {busy === tw.id ? (
                                <Loader2 size={10} className="animate-spin" />
                              ) : (
                                tt("Применить", "Apply")
                              )}
                            </button>
                          )}
                        </div>
                        {isOpen && (
                          <div className="space-y-1.5 border-t border-white/[0.04] bg-ink-900/30 px-2.5 py-2 text-[10px] leading-snug">
                            <div className="text-mist-400">{tx.why}</div>
                            <div className="flex items-start gap-1.5 text-mist-500">
                              <Zap size={10} className="mt-[2px] shrink-0 text-mint-400/70" />
                              {tx.gain}
                            </div>
                            <div className="rounded bg-ink-800/60 px-2 py-1 text-[9.5px] text-mist-500">
                              {tt("Сейчас", "Now")}: {tx.detail}
                            </div>
                          </div>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })}
        </div>
      )}

      <div className="mt-3 flex items-center gap-2 rounded-lg border border-white/[0.05] bg-ink-900/60 px-3 py-2 text-[10.5px] text-mist-500">
        <History size={11} />
        {tt(
          "Каждое изменение записывается в журнал и откатывается кнопкой «Откатить всё».",
          "Every change is written to the journal and can be undone with “Revert all”."
        )}
      </div>
    </div>
  );
}
