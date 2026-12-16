import { useEffect, useMemo, useState } from "react";
import {
  Search,
  Loader2,
  Package,
  Trash2,
  FolderOpen,
  AlertTriangle,
  CheckCircle2,
  FileBox,
  KeyRound,
  ShieldCheck,
  ArrowDownAZ,
  ArrowDownWideNarrow,
  CalendarDays,
  Clock,
} from "lucide-react";
import { api, type Program, type LeftoverScan } from "../lib/api";
import { formatBytes, formatNumber } from "../lib/format";
import { cn } from "../lib/cn";
import { Tip } from "./Tip";
import { useT } from "../lib/i18n";

type Phase = "list" | "waiting" | "leftovers";

export default function ProgramsView() {
  const tt = useT();
  const [programs, setPrograms] = useState<Program[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState<Program | null>(null);
  const [phase, setPhase] = useState<Phase>("list");
  const [scan, setScan] = useState<LeftoverScan | null>(null);
  const [scanning, setScanning] = useState(false);
  const [checkedFiles, setCheckedFiles] = useState<Set<string>>(new Set());
  const [checkedKeys, setCheckedKeys] = useState<Set<string>>(new Set());
  const [removing, setRemoving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [icons, setIcons] = useState<Record<string, string>>({});
  // filters
  const [sort, setSort] = useState<"name" | "size" | "date">("name");
  const [dirFilter, setDirFilter] = useState<"all" | "C:" | "other">("all");
  const [dateFilter, setDateFilter] = useState<"all" | "30" | "180" | "365" | "old">(
    "all"
  );

  async function load() {
    setLoading(true);
    try {
      setPrograms(await api.programs());
    } finally {
      setLoading(false);
    }
    // icons are extracted in the background: the list shows up first
    api
      .programIcons()
      .then((pairs) => {
        const map: Record<string, string> = {};
        for (const [id, uri] of pairs) map[id] = uri;
        setIcons(map);
      })
      .catch(() => {});
  }

  useEffect(() => {
    load();
  }, []);

  /** "20240315" -> Date, or null when the installer did not record it. */
  function parseDate(raw: string): Date | null {
    if (!raw || raw.length < 8) return null;
    const y = Number(raw.slice(0, 4));
    const m = Number(raw.slice(4, 6));
    const d = Number(raw.slice(6, 8));
    if (!y || !m || !d) return null;
    const dt = new Date(y, m - 1, d);
    return Number.isNaN(dt.getTime()) ? null : dt;
  }

  function monthsAgo(dt: Date | null): number {
    if (!dt) return -1;
    const now = new Date();
    return (
      (now.getFullYear() - dt.getFullYear()) * 12 +
      (now.getMonth() - dt.getMonth())
    );
  }

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    let list = programs;

    if (q) {
      list = list.filter(
        (p) =>
          p.name.toLowerCase().includes(q) ||
          p.publisher.toLowerCase().includes(q) ||
          p.install_location.toLowerCase().includes(q)
      );
    }

    if (dirFilter !== "all") {
      list = list.filter((p) => {
        const onC = p.install_location.toUpperCase().startsWith("C:");
        return dirFilter === "C:" ? onC : !onC;
      });
    }

    if (dateFilter !== "all") {
      list = list.filter((p) => {
        const dt = parseDate(p.install_date);
        if (!dt) return false;
        const months = monthsAgo(dt);
        if (dateFilter === "30") return months <= 1;
        if (dateFilter === "180") return months <= 6;
        if (dateFilter === "365") return months <= 12;
        return months > 12; // "old"
      });
    }

    const arr = [...list];
    if (sort === "name") {
      arr.sort((a, b) => a.name.localeCompare(b.name, "ru"));
    } else if (sort === "size") {
      arr.sort((a, b) => b.size_kb - a.size_kb);
    } else {
      arr.sort((a, b) => {
        const da = parseDate(a.install_date)?.getTime() ?? 0;
        const db = parseDate(b.install_date)?.getTime() ?? 0;
        return db - da;
      });
    }
    return arr;
  }, [programs, query, sort, dirFilter, dateFilter]);

  async function uninstall(p: Program) {
    setMessage(null);
    try {
      await api.runUninstaller(p.id, false);
      // The native uninstaller is now on screen. We must not scan leftovers
      // until it finishes, otherwise we only find the files it still needs.
      setActive(p);
      setPhase("waiting");
    } catch (e) {
      setMessage(String(e));
    }
  }

  async function scanAfterUninstall(p: Program) {
    setPhase("leftovers");
    setScanning(true);
    try {
      const s = await api.scanLeftovers(p.id);
      setScan(s);
      setCheckedFiles(new Set(s.files.map((f) => f.path)));
      setCheckedKeys(new Set(s.keys.map((k) => k.path)));
    } catch (e) {
      setMessage(String(e));
    } finally {
      setScanning(false);
    }
  }

  async function removeLeftovers() {
    if (!scan) return;
    setRemoving(true);
    try {
      const res = await api.removeLeftovers(
        [...checkedFiles],
        [...checkedKeys]
      );
      setMessage(
        `Очищено ${res.removed} элементов · освобождено ${formatBytes(res.freed)}` +
          (res.failed.length ? ` · не удалось: ${res.failed.length}` : "")
      );
      await load();
      setPhase("list");
      setActive(null);
      setScan(null);
    } finally {
      setRemoving(false);
    }
  }

  function toggle(set: Set<string>, setter: (s: Set<string>) => void, v: string) {
    const next = new Set(set);
    if (next.has(v)) next.delete(v);
    else next.add(v);
    setter(next);
  }

  if (phase === "waiting" && active) {
    return (
      <div className="flex h-full flex-col">
        <div className="flex items-center gap-3 pb-4">
          <button
            onClick={() => {
              setPhase("list");
              setActive(null);
            }}
            className="rounded-lg border border-white/[0.08] px-3 py-1.5 text-[12px] text-mist-400 transition hover:text-mist-100"
          >
            ← {tt("Назад", "Back")}
          </button>
          <div>
            <h2 className="text-[15px] font-semibold text-mist-100">{active.name}</h2>
            <p className="text-[11px] text-mist-400">{tt("Удаление", "Uninstall")}</p>
          </div>
        </div>

        <div className="flex flex-1 flex-col items-center justify-center gap-4 text-center">
          <div className="flex h-16 w-16 items-center justify-center rounded-full bg-amber-500/10">
            <Package size={26} className="text-amber-500" />
          </div>
          <div className="max-w-[380px]">
            <div className="text-[14px] font-semibold text-mist-100">
              {tt(
                "Завершите удаление в открывшемся окне",
                "Finish the uninstall in the window that opened"
              )}
            </div>
            <p className="mt-2 text-[12px] leading-relaxed text-mist-400">
              {tt(
                "Сейчас работает штатный деинсталлятор. Когда он закончит, нажмите кнопку ниже — WinCleaner поищет оставшиеся папки и ключи реестра.",
                "The program's own uninstaller is running. When it finishes, press the button below — WinCleaner will look for leftover folders and registry keys."
              )}
            </p>
          </div>
          <button
            onClick={() => scanAfterUninstall(active)}
            className="flex items-center gap-2 rounded-lg bg-mint-500 px-4 py-2 text-[12px] font-semibold text-white transition hover:bg-mint-400"
          >
            <CheckCircle2 size={14} />
            {tt(
              "Деинсталлятор завершён — искать остатки",
              "Uninstaller finished — scan for leftovers"
            )}
          </button>
          <button
            onClick={() => {
              setPhase("list");
              setActive(null);
            }}
            className="text-[11px] text-mist-500 underline-offset-2 hover:text-mist-300 hover:underline"
          >
            {tt("Пропустить поиск остатков", "Skip the leftover scan")}
          </button>
        </div>
      </div>
    );
  }

  if (phase === "leftovers" && active) {
    const fileTotal = (scan?.files ?? [])
      .filter((f) => checkedFiles.has(f.path))
      .reduce((a, b) => a + b.size, 0);

    return (
      <div className="flex h-full flex-col">
        <div className="flex items-center gap-3 pb-4">
          <button
            onClick={() => {
              setPhase("list");
              setActive(null);
              setScan(null);
              setMessage(null);
            }}
            className="rounded-lg border border-white/[0.08] px-3 py-1.5 text-[12px] text-mist-400 transition hover:text-mist-100"
          >
            ← Назад
          </button>
          <div>
            <h2 className="text-[15px] font-semibold text-mist-100">{active.name}</h2>
            <p className="text-[11px] text-mist-400">Поиск остатков после удаления</p>
          </div>
        </div>

        {scan?.registry_backup && (
          <div className="mb-3 flex items-center gap-2 rounded-lg border border-iris-500/20 bg-iris-500/[0.06] px-3 py-2 text-[11px] text-iris-400">
            <ShieldCheck size={13} />
            Резервная копия реестра сохранена:
            <button
              onClick={() => api.openRegistryBackups()}
              className="ml-1 underline underline-offset-2 hover:text-iris-300"
            >
              открыть папку
            </button>
          </div>
        )}

        {message && (
          <div className="mb-3 flex items-center gap-2 rounded-lg border border-mint-500/20 bg-mint-500/[0.07] px-3 py-2 text-[12px] text-mint-400">
            <CheckCircle2 size={13} />
            {message}
          </div>
        )}

        {scanning ? (
          <div className="flex flex-1 items-center justify-center">
            <div className="flex flex-col items-center gap-3 text-mist-400">
              <Loader2 size={22} className="animate-spin text-mint-400" />
              <span className="text-[12px]">Сканирую остатки...</span>
            </div>
          </div>
        ) : (
          <div className="grid min-h-0 flex-1 grid-cols-2 gap-3">
            <div className="flex min-h-0 flex-col rounded-xl border border-white/[0.06] bg-ink-850/50">
              <div className="flex items-center gap-2 border-b border-white/[0.05] px-3 py-2.5 text-[12px] font-medium text-mist-200">
                <FolderOpen size={14} className="text-amber-500" />
                Файлы и папки
                <span className="tabular ml-auto text-mist-400">
                  {formatBytes(fileTotal)}
                </span>
              </div>
              <div className="min-h-0 flex-1 overflow-y-auto p-2">
                {scan?.files.length === 0 && (
                  <p className="p-3 text-[12px] text-mist-500">Ничего не найдено.</p>
                )}
                {scan?.files.map((f) => (
                  <label
                    key={f.path}
                    className="flex cursor-pointer items-start gap-2 rounded-md px-2 py-1.5 hover:bg-white/[0.02]"
                  >
                    <input
                      type="checkbox"
                      checked={checkedFiles.has(f.path)}
                      onChange={() => toggle(checkedFiles, setCheckedFiles, f.path)}
                      className="mt-0.5 h-3.5 w-3.5 accent-[#2fd6a5]"
                    />
                    <span className="min-w-0 flex-1">
                      <span className="block truncate text-[12px] text-mist-300" title={f.path}>
                        {f.path}
                      </span>
                      <span className="tabular text-[10px] text-mist-500">
                        {formatBytes(f.size)}
                      </span>
                    </span>
                  </label>
                ))}
              </div>
            </div>

            <div className="flex min-h-0 flex-col rounded-xl border border-white/[0.06] bg-ink-850/50">
              <div className="flex items-center gap-2 border-b border-white/[0.05] px-3 py-2.5 text-[12px] font-medium text-mist-200">
                <KeyRound size={14} className="text-iris-400" />
                Ключи реестра
                <span className="tabular ml-auto text-mist-400">
                  {scan?.keys.length ?? 0}
                </span>
              </div>
              <div className="min-h-0 flex-1 overflow-y-auto p-2">
                {scan?.keys.length === 0 && (
                  <p className="p-3 text-[12px] text-mist-500">Ничего не найдено.</p>
                )}
                {scan?.keys.map((k) => (
                  <label
                    key={k.path}
                    className="flex cursor-pointer items-start gap-2 rounded-md px-2 py-1.5 hover:bg-white/[0.02]"
                  >
                    <input
                      type="checkbox"
                      checked={checkedKeys.has(k.path)}
                      onChange={() => toggle(checkedKeys, setCheckedKeys, k.path)}
                      className="mt-0.5 h-3.5 w-3.5 accent-[#8f99ff]"
                    />
                    <span className="min-w-0 flex-1 truncate text-[11px] text-mist-300" title={k.path}>
                      {k.path}
                    </span>
                  </label>
                ))}
              </div>
            </div>
          </div>
        )}

        <div className="mt-3 flex items-center gap-3">
          <div className="flex items-center gap-1.5 text-[11px] text-mist-500">
            <AlertTriangle size={12} className="text-amber-500" />
            Проверьте список — удаление необратимо
          </div>
          <button
            onClick={removeLeftovers}
            disabled={removing || (checkedFiles.size === 0 && checkedKeys.size === 0)}
            className="ml-auto flex items-center gap-2 rounded-lg bg-rose-500/90 px-4 py-2 text-[12px] font-semibold text-white transition hover:bg-rose-500 disabled:opacity-40"
          >
            {removing ? <Loader2 size={14} className="animate-spin" /> : <Trash2 size={14} />}
            Удалить остатки ({checkedFiles.size + checkedKeys.size})
          </button>
        </div>
      </div>
    );
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-center justify-between pb-3">
        <div>
          <h2 className="text-[14px] font-semibold text-mist-100">
            {tt("Программы", "Programs")}
          </h2>
          <p className="text-[10.5px] text-mist-400">
            {formatNumber(programs.length)}{" "}
            {tt("установленных приложений", "installed applications")}
            {filtered.length !== programs.length && (
              <span className="text-mist-500">
                {" "}
                · {tt("показано", "showing")} {filtered.length}
              </span>
            )}
          </p>
        </div>
        <div className="relative">
          <Search size={13} className="absolute left-2.5 top-1/2 -translate-y-1/2 text-mist-500" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={tt(
              "Поиск по названию, издателю, пути",
              "Search by name, publisher, path"
            )}
            className="w-64 rounded-lg border border-white/[0.08] bg-ink-800/70 py-1.5 pl-8 pr-3 text-[11px] text-mist-100 outline-none transition placeholder:text-mist-500 focus:border-mint-500/40"
          />
        </div>
      </div>

      {/* filter / sort bar */}
      <div className="mb-2 flex flex-wrap items-center gap-1.5">
        <div className="flex items-center rounded-lg border border-white/[0.07] bg-ink-850/70 p-0.5">
          <SortChip
            active={sort === "name"}
            onClick={() => setSort("name")}
            label={tt("По имени", "By name")}
            icon={<ArrowDownAZ size={10} />}
          />
          <SortChip
            active={sort === "size"}
            onClick={() => setSort("size")}
            label={tt("По размеру", "By size")}
            icon={<ArrowDownWideNarrow size={10} />}
          />
          <SortChip
            active={sort === "date"}
            onClick={() => setSort("date")}
            label={tt("По дате", "By date")}
            icon={<CalendarDays size={10} />}
          />
        </div>

        <div className="flex items-center rounded-lg border border-white/[0.07] bg-ink-850/70 p-0.5">
          <SortChip
            active={dirFilter === "all"}
            onClick={() => setDirFilter("all")}
            label={tt("Все диски", "All disks")}
          />
          <SortChip
            active={dirFilter === "C:"}
            onClick={() => setDirFilter("C:")}
            label={tt("Системный", "System")}
          />
          <SortChip
            active={dirFilter === "other"}
            onClick={() => setDirFilter("other")}
            label={tt("Другие", "Other")}
          />
        </div>

        <div className="flex items-center rounded-lg border border-white/[0.07] bg-ink-850/70 p-0.5">
          <SortChip
            active={dateFilter === "all"}
            onClick={() => setDateFilter("all")}
            label={tt("Любая дата", "Any date")}
          />
          <SortChip
            active={dateFilter === "30"}
            onClick={() => setDateFilter("30")}
            label={tt("мес.", "1 mo")}
          />
          <SortChip
            active={dateFilter === "180"}
            onClick={() => setDateFilter("180")}
            label={tt("6 мес.", "6 mo")}
          />
          <SortChip
            active={dateFilter === "365"}
            onClick={() => setDateFilter("365")}
            label={tt("год", "1 yr")}
          />
          <SortChip
            active={dateFilter === "old"}
            onClick={() => setDateFilter("old")}
            label={tt("старше года", "older")}
          />
        </div>

        {(sort !== "name" || dirFilter !== "all" || dateFilter !== "all" || query) && (
          <button
            onClick={() => {
              setSort("name");
              setDirFilter("all");
              setDateFilter("all");
              setQuery("");
            }}
            className="rounded-lg px-2 py-1 text-[10.5px] text-mist-500 transition hover:text-mist-200"
          >
            {tt("сбросить", "reset")}
          </button>
        )}
      </div>

      {message && (
        <div className="mb-3 flex items-center gap-2 rounded-lg border border-mint-500/20 bg-mint-500/[0.07] px-3 py-2 text-[12px] text-mint-400">
          <CheckCircle2 size={13} />
          {message}
        </div>
      )}

      {loading ? (
        <div className="flex flex-1 items-center justify-center">
          <Loader2 size={22} className="animate-spin text-mint-400" />
        </div>
      ) : (
        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          {filtered.map((p) => {
            const dt = parseDate(p.install_date);
            const months = monthsAgo(dt);
            return (
              <div
                key={p.id}
                className="group flex items-center gap-3 rounded-xl border border-white/[0.05] bg-ink-850/40 px-3 py-2.5 transition hover:border-white/[0.1] hover:bg-ink-850/70"
              >
                <div
                  className="flex h-9 w-9 shrink-0 items-center justify-center overflow-hidden rounded-md border border-white/[0.06] bg-ink-800"
                  title={p.install_location || p.name}
                >
                  {icons[p.id] ? (
                    <img
                      src={icons[p.id]}
                      alt=""
                      className="h-7 w-7 object-contain"
                      draggable={false}
                    />
                  ) : (
                    <Package size={15} className="text-mist-500" />
                  )}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-1.5">
                    <span className="truncate text-[13px] font-medium text-mist-100">
                      {p.name}
                    </span>
                    {months > 24 && (
                      <Tip
                        label={tt(
                          "Установлена больше двух лет назад — возможно, больше не нужна",
                          "Installed more than two years ago — you may no longer need it"
                        )}
                      >
                        <Clock size={10} className="shrink-0 text-mist-500" />
                      </Tip>
                    )}
                  </div>
                  <div className="truncate text-[11px] text-mist-500">
                    {p.publisher || tt("Неизвестный издатель", "Unknown publisher")}
                    {p.version ? ` · ${p.version}` : ""}
                  </div>
                </div>
                <div className="shrink-0 text-right">
                  <div className="tabular text-[11px] text-mist-400">
                    {p.size_kb > 0 ? formatBytes(p.size_kb * 1024) : "—"}
                  </div>
                  <div className="tabular text-[9.5px] text-mist-500">
                    {dt
                      ? dt.toLocaleDateString(tt("ru-RU", "en-US"), {
                          day: "2-digit",
                          month: "2-digit",
                          year: "2-digit",
                        })
                      : tt("дата —", "no date")}
                  </div>
                </div>
                <div
                  className="shrink-0 rounded-md bg-ink-800 px-1.5 py-0.5 text-[10px] text-mist-500"
                  title={
                    p.install_location || tt("Расположение не указано", "No location")
                  }
                >
                  {p.install_location
                    ? p.install_location.slice(0, 2).toUpperCase()
                    : p.hive}
                </div>
                <button
                  onClick={() => uninstall(p)}
                  className={cn(
                    "flex shrink-0 items-center gap-1.5 rounded-lg border border-rose-500/20 px-2.5 py-1.5 text-[11px] font-medium text-rose-400 transition",
                    "opacity-0 group-hover:opacity-100 hover:bg-rose-500/10"
                  )}
                >
                  <Trash2 size={12} />
                  {tt("Удалить", "Uninstall")}
                </button>
              </div>
            );
          })}
          {filtered.length === 0 && (
            <div className="py-16 text-center text-[13px] text-mist-500">
              {tt("Ничего не найдено", "Nothing found")}
            </div>
          )}
        </div>
      )}

      <div className="mt-3 flex items-center gap-2 rounded-lg border border-white/[0.05] bg-ink-900/60 px-3 py-2 text-[11px] text-mist-500">
        <FileBox size={12} />
        {tt(
          "Запускается штатный деинсталлятор, затем WinCleaner ищет остатки. Перед изменением реестра создаётся резервная копия .reg",
          "The program's own uninstaller runs first, then WinCleaner looks for leftovers. A .reg backup is created before touching the registry."
        )}
      </div>
    </div>
  );
}

function SortChip({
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
