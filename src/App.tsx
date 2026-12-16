import { useEffect, useState } from "react";
import {
  Sparkles,
  Package,
  Power,
  HardDrive,
  Minus,
  Square,
  X,
  ScanLine,
  ShieldCheck,
  ShieldAlert,
  Send,
  MessageCircle,
  User,
  CheckCircle2,
  Copy,
  ExternalLink,
  Gauge,
  Download,
  Languages,
  Check,
  Settings,
} from "lucide-react";
import Dashboard from "./components/Dashboard";
import CacheView from "./components/CacheView";
import ProgramsView from "./components/ProgramsView";
import StartupView from "./components/StartupView";
import DiskMapView from "./components/DiskMapView";
import SettingsView from "./components/SettingsView";
import OptimizeView from "./components/OptimizeView";
import CatalogView from "./components/CatalogView";
import LivePanel from "./components/LivePanel";
import { Tip } from "./components/Tip";
import { api, windowCtl } from "./lib/api";
import { copyText, openExternal } from "./lib/links";
import { cn } from "./lib/cn";
import { LANGUAGES, useLang, useT, syncLangWithBackend } from "./lib/i18n";

type Tab = "clean" | "optimize" | "programs" | "startup" | "catalog" | "disk" | "settings";

/** Tab titles are resolved per language at render time. */
const TABS: {
  id: Tab;
  ru: string;
  en: string;
  icon: typeof Sparkles;
  hintRu: string;
  hintEn: string;
}[] = [
  {
    id: "clean",
    ru: "Чистка",
    en: "Cleanup",
    icon: Sparkles,
    hintRu: "Кеши и мусор на всех дисках",
    hintEn: "Caches and junk on every disk",
  },
  {
    id: "optimize",
    ru: "Оптимизация",
    en: "Optimization",
    icon: Gauge,
    hintRu: "Твики с откатом",
    hintEn: "Tweaks with rollback",
  },
  {
    id: "programs",
    ru: "Программы",
    en: "Programs",
    icon: Package,
    hintRu: "Удаление и остатки",
    hintEn: "Uninstall and leftovers",
  },
  {
    id: "startup",
    ru: "Автозагрузка",
    en: "Startup",
    icon: Power,
    hintRu: "Что стартует с Windows",
    hintEn: "What launches with Windows",
  },
  {
    id: "catalog",
    ru: "Установка",
    en: "Install",
    icon: Download,
    hintRu: "Программы и драйверы",
    hintEn: "Apps and drivers",
  },
  {
    id: "disk",
    ru: "Карта диска",
    en: "Disk map",
    icon: HardDrive,
    hintRu: "Где занимает место",
    hintEn: "Where the space goes",
  },
  {
    id: "settings",
    ru: "Настройки",
    en: "Settings",
    icon: Settings,
    hintRu: "Что нельзя удалять",
    hintEn: "What must not be deleted",
  },
];

const AUTHOR = {
  name: "Winlein",
  tg: "@Winlein",
  tgUrl: "https://t.me/Winlein",
  discordTag: "Winlein",
  discordId: "390769065720807424",
  discordUrl: "https://discord.com/users/390769065720807424",
};

/** One contact line: click opens the profile, the copy button copies the link. */
function ContactRow({
  icon,
  label,
  value,
  badge,
  url,
  accent,
  copied,
  onCopied,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  badge?: string;
  url: string;
  accent: string;
  copied: string;
  onCopied: (msg: string) => void;
}) {
  const [hover, setHover] = useState(false);
  const t = useT();

  return (
    <div
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      className="flex items-center gap-2 rounded-md border border-white/[0.07] bg-ink-800/60 px-3 py-2.5 transition"
      style={{
        borderColor: hover ? accent : undefined,
        background: hover ? `${accent}14` : undefined,
      }}
    >
      {icon}
      <button
        onClick={() => openExternal(url)}
        className="flex min-w-0 flex-1 items-center gap-1.5 text-left"
        title={url}
      >
        <span className="text-[12px] text-mist-400">{label}</span>
        <span className="ml-auto flex items-center gap-1.5">
          <span className="truncate text-[12px] font-medium text-mist-100">{value}</span>
          {badge && (
            <span className="tabular shrink-0 rounded bg-ink-750 px-1.5 py-0.5 text-[10px] text-mist-500">
              {badge}
            </span>
          )}
        </span>
        <ExternalLink size={11} className="ml-1 shrink-0 text-mist-500" />
      </button>
      <button
        onClick={async () => {
          const ok = await copyText(url);
          onCopied(ok ? copied : t("Не удалось скопировать", "Could not copy"));
        }}
        className="shrink-0 rounded p-1.5 text-mist-500 transition hover:bg-ink-750 hover:text-mist-100"
        title={t("Скопировать ссылку", "Copy link")}
      >
        <Copy size={12} />
      </button>
    </div>
  );
}

export default function App() {
  const [tab, setTab] = useState<Tab>("clean");
  const t = useT();
  const [lang, setLang] = useLang();
  const [langOpen, setLangOpen] = useState(false);
  /* Tabs are mounted on first visit and then stay mounted (just hidden), so a
     list keeps its scroll position and nothing re-measures and jumps. */
  const [visited, setVisited] = useState<Set<Tab>>(new Set(["clean"]));
  const [junkTotal, setJunkTotal] = useState(0);
  const [junkCount, setJunkCount] = useState(0);
  const [elevated, setElevated] = useState<boolean | null>(null);
  const [elevating, setElevating] = useState(false);
  const [elevError, setElevError] = useState<string | null>(null);
  const [showAbout, setShowAbout] = useState(false);
  const [copied, setCopied] = useState<string | null>(null);

  function flash(msg: string) {
    setCopied(msg);
    setTimeout(() => setCopied((cur) => (cur === msg ? null : cur)), 2000);
  }

  useEffect(() => {
    // keep the Rust side in the same language as the interface
    syncLangWithBackend();
    api
      .isElevated()
      .then((s) => setElevated(s.elevated))
      .catch(() => setElevated(false));
  }, []);

  async function elevate() {
    setElevating(true);
    setElevError(null);
    try {
      await api.requestElevation();
    } catch (e) {
      setElevError(String(e));
      setElevating(false);
    }
  }

  function go(next: Tab) {
    setVisited((prev) => (prev.has(next) ? prev : new Set([...prev, next])));
    setTab(next);
  }

  // Ctrl+1..6 switches tabs, so the app feels keyboard-driven.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!e.ctrlKey || e.altKey) return;
      const idx = Number(e.key) - 1;
      if (idx >= 0 && idx < TABS.length) {
        e.preventDefault();
        go(TABS[idx].id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // The language menu is a floating panel, so it has to close on an outside
  // click and on Escape — otherwise it hangs open over the title bar.
  useEffect(() => {
    if (!langOpen) return;
    const onDown = (e: PointerEvent) => {
      if (!(e.target instanceof Element)) return;
      if (!e.target.closest("[data-lang-menu]")) setLangOpen(false);
    };
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setLangOpen(false);
    };
    window.addEventListener("pointerdown", onDown);
    window.addEventListener("keydown", onEsc);
    return () => {
      window.removeEventListener("pointerdown", onDown);
      window.removeEventListener("keydown", onEsc);
    };
  }, [langOpen]);

  const gb = (junkTotal / 1024 / 1024 / 1024).toFixed(1);
  const active = TABS.find((x) => x.id === tab)!;
  const activeLabel = lang === "en" ? active.en : active.ru;
  const activeHint = lang === "en" ? active.hintEn : active.hintRu;

  return (
    <div className="flex h-full flex-col bg-ink-950 text-mist-200">
      {/* ---------- Title bar ---------- */}
      <div className="app-drag flex h-11 shrink-0 items-center border-b border-white/[0.06] bg-ink-900 px-3">
        <div className="flex items-center gap-2">
          <div className="flex h-[24px] w-[24px] items-center justify-center rounded-[7px] bg-mint-500">
            <ScanLine size={14} className="text-white" strokeWidth={2.6} />
          </div>
          <span className="text-[13.5px] font-semibold tracking-tight text-mist-100">
            WinCleaner
          </span>
          <span className="rounded border border-white/[0.08] px-1.5 py-[1px] text-[10px] font-medium text-mist-500">
            0.4.0
          </span>
        </div>

        <div className="no-drag ml-auto flex items-center">
          {/* language switcher — deliberately prominent, it was too faint */}
          <div className="relative mr-2" data-lang-menu>
            <button
              onClick={() => setLangOpen((v) => !v)}
              title={t("Сменить язык", "Change language")}
              className={cn(
                "flex h-7 items-center gap-1.5 rounded-md border px-2 text-[11px] font-semibold transition",
                langOpen
                  ? "border-mint-500/50 bg-mint-500/15 text-mint-400"
                  : "border-white/15 bg-ink-800 text-mist-200 hover:border-mint-500/40 hover:text-mint-400"
              )}
            >
              <Languages size={13} className="text-mint-400" />
              <span className="uppercase tracking-wide">
                {LANGUAGES.find((l) => l.id === lang)?.flag}
              </span>
            </button>
            {langOpen && (
              <div className="animate-rise absolute right-0 top-8 z-50 w-[196px] overflow-hidden rounded-lg border border-white/10 bg-ink-850 shadow-[0_12px_32px_rgba(0,0,0,0.6)]">
                {LANGUAGES.map((l) => (
                  <button
                    key={l.id}
                    onClick={() => {
                      setLang(l.id);
                      setLangOpen(false);
                    }}
                    className="flex w-full items-center gap-2 px-2.5 py-2 text-left transition hover:bg-ink-750"
                  >
                    <span className="flex h-5 w-7 items-center justify-center rounded bg-ink-800 text-[9px] font-bold tracking-wide text-mist-300">
                      {l.flag}
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="block text-[11.5px] font-medium text-mist-100">
                        {t(l.country === "Россия" ? "Россия" : "США", l.country === "Россия" ? "Russia" : "United States")}
                      </span>
                      <span className="block text-[9.5px] text-mist-500">
                        {l.native}
                      </span>
                    </span>
                    {lang === l.id && <Check size={12} className="text-mint-400" />}
                  </button>
                ))}
              </div>
            )}
          </div>

          <button
            onClick={() => windowCtl.minimize()}
            title={t("Свернуть", "Minimize")}
            className="flex h-7 w-10 items-center justify-center rounded text-mist-400 transition hover:bg-ink-750 hover:text-mist-100"
          >
            <Minus size={14} />
          </button>
          <button
            onClick={() => windowCtl.toggleMaximize()}
            title={t("Развернуть", "Maximize")}
            className="flex h-7 w-10 items-center justify-center rounded text-mist-400 transition hover:bg-ink-750 hover:text-mist-100"
          >
            <Square size={10} />
          </button>
          <button
            onClick={() => windowCtl.close()}
            title={t("Закрыть", "Close")}
            className="flex h-7 w-10 items-center justify-center rounded text-mist-400 transition hover:bg-[#c42b1c] hover:text-white"
          >
            <X size={15} />
          </button>
        </div>
      </div>

      <div className="flex min-h-0 flex-1">
        {/* ---------- Sidebar ---------- */}
        <aside className="flex w-[266px] shrink-0 flex-col border-r border-white/[0.06] bg-ink-900">
          <nav className="space-y-[3px] p-2.5">
            {TABS.map((navTab, i) => {
              const Icon = navTab.icon;
              const isActive = tab === navTab.id;
              const label = lang === "en" ? navTab.en : navTab.ru;
              const hint = lang === "en" ? navTab.hintEn : navTab.hintRu;
              return (
                <Tip
                  key={navTab.id}
                  label={
                    <>
                      {hint}
                      <span className="ml-1 text-mist-500">Ctrl+{i + 1}</span>
                    </>
                  }
                  side="right"
                  block
                >
                  <button
                    onClick={() => go(navTab.id)}
                    className={cn(
                      "group flex w-full items-center gap-2.5 rounded-md px-2.5 py-[9px] text-left transition",
                      isActive ? "bg-ink-800" : "hover:bg-ink-850/70"
                    )}
                  >
                    <Icon
                      size={16}
                      className={cn(
                        "shrink-0 transition",
                        isActive ? "text-mint-500" : "text-mist-500"
                      )}
                    />
                    <div className="min-w-0 flex-1">
                      <div
                        className={cn(
                          "text-[13px] leading-tight",
                          isActive
                            ? "font-semibold text-mist-100"
                            : "font-medium text-mist-300"
                        )}
                      >
                        {label}
                      </div>
                    </div>
                    {isActive && (
                      <span className="h-4 w-[3px] rounded-full bg-mint-500" />
                    )}
                  </button>
                </Tip>
              );
            })}
          </nav>

          <div className="mt-auto space-y-2 p-2.5">
            <div className="rounded-lg border border-white/[0.06] bg-ink-850 p-3">
              <div className="text-[11px] text-mist-500">
                {t("Можно освободить", "Can be freed")}
              </div>
              <div className="mt-0.5 flex items-baseline gap-1">
                <span className="tabular text-[22px] font-semibold leading-none text-mist-100">
                  {gb}
                </span>
                <span className="text-[11.5px] text-mist-400">
                  {t("ГБ", "GB")}
                </span>
              </div>
              <div className="mt-1 text-[11px] text-mist-500">
                {junkCount} {t("элементов", "items")}
              </div>
            </div>

            {elevated === false && (
              <button
                onClick={elevate}
                disabled={elevating}
                className="w-full rounded-lg border border-amber-500/25 bg-amber-500/[0.06] px-2.5 py-2 text-left transition hover:bg-amber-500/[0.1] disabled:opacity-60"
              >
                <div className="flex items-center gap-1.5 text-[11.5px] font-medium text-amber-500">
                  {elevating ? (
                    <ScanLine size={12} className="animate-pulse" />
                  ) : (
                    <ShieldAlert size={12} />
                  )}
                  {elevating
                    ? t("Запрашиваю права…", "Requesting rights…")
                    : t("Обычные права", "Standard rights")}
                </div>
                <div className="mt-0.5 text-[10.5px] leading-snug text-mist-500">
                  {t(
                    "Нажмите для доступа к системным кешам",
                    "Click for access to system caches"
                  )}
                </div>
              </button>
            )}

            {elevated && (
              <div className="flex items-center gap-1.5 rounded-lg border border-mint-500/25 bg-mint-500/[0.07] px-2.5 py-2">
                <ShieldCheck size={12} className="shrink-0 text-mint-400" />
                <span className="text-[11px] font-medium text-mint-400">
                  {t("Права администратора", "Administrator rights")}
                </span>
              </div>
            )}

            {elevError && (
              <div className="rounded-lg border border-rose-500/20 bg-rose-500/[0.07] px-2 py-1.5 text-[10.5px] leading-snug text-rose-500">
                {elevError}
              </div>
            )}

            <button
              onClick={() => setShowAbout(true)}
              className="flex w-full items-center gap-2 rounded-lg border border-white/[0.06] bg-ink-850 px-2.5 py-2 text-left transition hover:border-ink-600"
            >
              <div className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-mint-500 text-[10px] font-bold text-white">
                W
              </div>
              <div className="min-w-0">
                <div className="text-[11.5px] font-medium leading-tight text-mist-200">
                  {AUTHOR.name}
                </div>
                <div className="truncate text-[10px] leading-tight text-mist-500">
                  {t("автор · контакты", "author · contacts")}
                </div>
              </div>
            </button>
          </div>
        </aside>

        {/* ---------- Content ---------- */}
        <main className="flex min-w-0 flex-1 flex-col bg-ink-950">
          <div className="shrink-0 border-b border-white/[0.05] bg-ink-900/50 px-4 py-2">
            <LivePanel enabled={!showAbout} />
          </div>

          {/* ---------- header ---------- */}
          <div className="mx-4 mt-3 flex shrink-0 items-center justify-between gap-3 rounded-lg border border-white/[0.06] bg-ink-850/60 px-3 py-2">
            <div className="flex min-w-0 items-center gap-2">
              <active.icon size={16} className="shrink-0 text-mint-500" />
              <h1 className="shrink-0 text-[15px] font-semibold text-mist-100">
                {activeLabel}
              </h1>
              <span className="h-3.5 w-px shrink-0 bg-white/10" />
              <span className="truncate text-[11.5px] text-mist-300">
                {activeHint}
              </span>
            </div>
            <span className="shrink-0 rounded-md bg-ink-800 px-1.5 py-0.5 text-[10px] text-mist-500">
              Ctrl+{TABS.findIndex((x) => x.id === tab) + 1}
            </span>
          </div>

          {/*
           * Every tab is mounted once and then hidden, never unmounted. That
           * keeps its scroll position and stops the content from re-measuring
           * (and visibly jumping) each time the user switches tabs.
           * The outer box is fixed height and does not scroll: each view owns
           * its own scrollable list, so the panel outline never moves.
           */}
          <div className="flex min-h-0 flex-1 flex-col p-4 pt-3">
            {visited.has("clean") && (
              <div
                className={cn(
                  "min-h-0 flex-1 flex-col gap-3",
                  tab === "clean" ? "flex" : "hidden"
                )}
              >
                <div className="shrink-0">
                  <Dashboard junkTotal={junkTotal} junkCount={junkCount} />
                </div>
                <div className="min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3">
                  <CacheView
                    onTotals={(total, count) => {
                      setJunkTotal(total);
                      setJunkCount(count);
                    }}
                  />
                </div>
              </div>
            )}
            {visited.has("optimize") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "optimize" ? "block" : "hidden"
                )}
              >
                <OptimizeView elevated={elevated} onElevate={elevate} />
              </div>
            )}
            {visited.has("programs") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "programs" ? "block" : "hidden"
                )}
              >
                <ProgramsView />
              </div>
            )}
            {visited.has("startup") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "startup" ? "block" : "hidden"
                )}
              >
                <StartupView />
              </div>
            )}
            {visited.has("catalog") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "catalog" ? "block" : "hidden"
                )}
              >
                <CatalogView />
              </div>
            )}
            {visited.has("disk") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "disk" ? "block" : "hidden"
                )}
              >
                <DiskMapView />
              </div>
            )}
            {visited.has("settings") && (
              <div
                className={cn(
                  "min-h-0 flex-1 rounded-lg border border-white/[0.06] bg-ink-900 p-3",
                  tab === "settings" ? "block" : "hidden"
                )}
              >
                <SettingsView />
              </div>
            )}
          </div>
        </main>
      </div>

      {/* ---------- About / contacts ---------- */}
      {showAbout && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-[2px]"
          onClick={() => setShowAbout(false)}
        >
          <div
            className="animate-rise w-[420px] overflow-hidden rounded-xl border border-white/10 bg-ink-850 shadow-[0_16px_48px_-12px_rgba(0,0,0,0.7)]"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-start gap-3 border-b border-white/[0.06] p-5">
              <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl bg-mint-500 text-[20px] font-bold text-white">
                W
              </div>
              <div className="min-w-0 flex-1">
                <div className="flex items-baseline gap-2">
                  <h3 className="text-[15px] font-semibold text-mist-100">WinCleaner</h3>
                  <span className="text-[11px] text-mist-500">v0.4.0</span>
                </div>
                <p className="mt-1 text-[11.5px] leading-relaxed text-mist-400">
                  {t(
                    "Чистка кешей на всех дисках, удаление программ с остатками, автозагрузка, твики с откатом, установка программ и драйверов, карта диска. Windows 10/11.",
                    "Cache cleaning on every disk, program removal with leftovers, startup manager, tweaks with rollback, app and driver setup, disk map. Windows 10/11."
                  )}
                </p>
              </div>
            </div>

            <div className="space-y-1.5 p-5 pt-4">
              <div className="mb-2 flex items-center gap-1.5 text-[11.5px] text-mist-500">
                <User size={12} />
                {t("Автор", "Author")} —
                <span className="font-medium text-mist-200">{AUTHOR.name}</span>
              </div>

              <ContactRow
                icon={<Send size={13} className="shrink-0 text-[#229ED9]" />}
                label="Telegram"
                value={AUTHOR.tg}
                url={AUTHOR.tgUrl}
                accent="#229ED9"
                copied={t(
                  "Ссылка на Telegram скопирована",
                  "Telegram link copied"
                )}
                onCopied={flash}
              />

              <ContactRow
                icon={<MessageCircle size={13} className="shrink-0 text-[#5865F2]" />}
                label="Discord"
                value={AUTHOR.discordTag}
                badge={AUTHOR.discordId}
                url={AUTHOR.discordUrl}
                accent="#5865F2"
                copied={t("Ссылка на Discord скопирована", "Discord link copied")}
                onCopied={flash}
              />

              {copied && (
                <div className="flex items-center gap-1.5 rounded-md border border-mint-500/20 bg-mint-500/[0.07] px-2.5 py-1.5 text-[10.5px] text-mint-400">
                  <CheckCircle2 size={11} />
                  {copied}
                </div>
              )}
            </div>

            <div className="flex justify-end border-t border-white/[0.06] bg-ink-900/60 px-5 py-3">
              <button
                onClick={() => setShowAbout(false)}
                className="rounded-md bg-mint-500 px-4 py-1.5 text-[12px] font-medium text-white transition hover:bg-mint-600"
              >
                {t("Закрыть", "Close")}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
