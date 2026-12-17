import { useEffect, useMemo, useRef, useState } from "react";
import {
  HardDrive,
  Loader2,
  RefreshCw,
  FolderOpen,
  ChevronRight,
  CornerDownRight,
  Folder,
  FileArchive,
  ArrowUpNarrowWide,
} from "lucide-react";
import { api, type DriveInfo, type DiskNode } from "../lib/api";
import { formatBytes } from "../lib/format";
import { cn } from "../lib/cn";
import { Tip, InfoDot } from "./Tip";
import { useT } from "../lib/i18n";

const COLORS = [
  "#4c9eea",
  "#9d7bea",
  "#e0a13a",
  "#e5534b",
  "#3fb9c9",
  "#b095f0",
  "#62c46e",
  "#dd8a4f",
];

export default function DiskMapView() {
  const tt = useT();
  const [drives, setDrives] = useState<DriveInfo[]>([]);
  const [activeDrive, setActiveDrive] = useState<string>("");
  const [tree, setTree] = useState<DiskNode | null>(null);
  const [loading, setLoading] = useState(false);
  const [drill, setDrill] = useState<{ node: DiskNode; depth: number }[]>([]);
  const [minSize, setMinSize] = useState(0);
  // Scans are slow; without a token the answer for a previously selected drive
  // can arrive last and be shown under the new drive's header.
  const scanToken = useRef(0);

  useEffect(() => {
    api
      .drives()
      .then((d) => {
        setDrives(d);
        // prefer the system drive, otherwise the first available volume
        const sys =
          d.find((x) => x.letter.toUpperCase() === "C:") ??
          d.find((x) => x.letter) ??
          d[0];
        if (sys) setActiveDrive(sys.letter);
      })
      .catch(() => setDrives([]));
  }, []);

  async function scan(root: string) {
    const token = ++scanToken.current;
    setLoading(true);
    setDrill([]);
    try {
      const t = await api.diskTree(root, 200);
      // Ignore a late answer for a drive the user already navigated away from.
      if (token === scanToken.current) setTree(t);
    } finally {
      if (token === scanToken.current) setLoading(false);
    }
  }

  useEffect(() => {
    if (activeDrive) scan(activeDrive);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeDrive]);

  /**
   * Loads one folder's contents.
   *
   * The backend used to pre-scan two levels and stop, so drilling to the third
   * showed an empty list even though the folder had items. Now every level is
   * fetched when it is opened, which is also why the response is much smaller.
   */
  async function openDir(node: DiskNode) {
    if (node.children.length > 0) {
      setDrill((prev) => [...prev, { node, depth: prev.length + 1 }]);
      return;
    }
    const token = ++scanToken.current;
    setLoading(true);
    try {
      const sub = await api.diskTree(node.path, 200);
      if (token !== scanToken.current) return;
      const filled: DiskNode = sub ? { ...node, ...sub, name: node.name } : node;
      setDrill((prev) => [...prev, { node: filled, depth: prev.length + 1 }]);
    } catch {
      setDrill((prev) => [...prev, { node, depth: prev.length + 1 }]);
    } finally {
      if (token === scanToken.current) setLoading(false);
    }
  }

  const current = drill.length > 0 ? drill[drill.length - 1].node : tree;

  const nodes = useMemo(() => {
    if (!current) return [];
    const list = current.children.slice().sort((a, b) => b.size - a.size);
    if (minSize === 0) return list;
    return list.filter((n) => n.size >= minSize);
  }, [current, minSize]);

  const totalSize = useMemo(
    () => nodes.reduce((a, b) => a + b.size, 0) || 1,
    [nodes]
  );

  const drive = drives.find((d) => d.letter === activeDrive);
  const used = drive ? drive.total - drive.free : 0;
  const usedPct = drive && drive.total ? (used / drive.total) * 100 : 0;

  return (
    <div className="flex h-full flex-col">
      <div className="flex items-start justify-between pb-2.5">
        <div>
          <h2 className="flex items-center gap-1.5 text-[14px] font-semibold text-mist-100">
            {tt("Карта диска", "Disk map")}
            <InfoDot
              text={tt(
                "Список дисков берётся у Windows, поэтому отображаются все локальные тома на любом компьютере. Содержимое папки читается при открытии — до 200 самых крупных объектов на уровень, а в заголовке видно, сколько в ней всего.",
                "The drive list comes from Windows, so every local volume shows up on any machine. A folder is read when you open it — the 200 largest items per level — and the header shows how many entries it holds in total."
              )}
            />
          </h2>
          <p className="text-[10.5px] text-mist-400">
            {current ? current.path : tt("Выберите диск", "Choose a drive")}
            {current && current.child_total > 0 && (
              <span className="ml-2 text-mist-500">
                ·{" "}
                {current.child_total > current.children.length
                  ? tt(
                      `${current.children.length} из ${current.child_total}`,
                      `${current.children.length} of ${current.child_total}`
                    )
                  : tt(
                      `${current.child_total}`,
                      `${current.child_total}`
                    )}{" "}
                {tt("объектов", "entries")}
              </span>
            )}
          </p>
        </div>
        <div className="flex items-center gap-1.5">
          <Tip
            label={tt(
              "Скрыть объекты меньше 100 МБ / 1 ГБ",
              "Hide items smaller than 100 MB / 1 GB"
            )}
          >
            <button
              onClick={() =>
                setMinSize((v) => (v === 0 ? 100 * 1024 * 1024 : v === 100 * 1024 * 1024 ? 1024 ** 3 : 0))
              }
              className={cn(
                "flex items-center gap-1.5 rounded-lg border px-2 py-1.5 text-[10.5px] font-medium transition",
                minSize > 0
                  ? "border-mint-500/30 bg-mint-500/[0.08] text-mint-400"
                  : "border-white/[0.08] bg-ink-800/70 text-mist-500"
              )}
            >
              <ArrowUpNarrowWide size={11} />
              {minSize === 0
                ? tt("все размеры", "all sizes")
                : minSize === 100 * 1024 * 1024
                ? tt("от 100 МБ", "100 MB+")
                : tt("от 1 ГБ", "1 GB+")}
            </button>
          </Tip>
          <button
            onClick={() => activeDrive && scan(activeDrive)}
            disabled={loading}
            className="flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-ink-800/70 px-2.5 py-1.5 text-[11px] font-medium text-mist-300 transition hover:border-white/15 hover:text-mist-100 disabled:opacity-50"
          >
            {loading ? (
              <Loader2 size={12} className="animate-spin" />
            ) : (
              <RefreshCw size={12} />
            )}
            {tt("Сканировать", "Scan")}
          </button>
        </div>
      </div>

      {/* ---------- drives ---------- */}
      <div className="mb-2 grid gap-2 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 2xl:grid-cols-6">
        {drives.map((d) => {
          const isActive = d.letter === activeDrive;
          const pct = d.total ? ((d.total - d.free) / d.total) * 100 : 0;
          const full = pct > 90;
          return (
            <button
              key={d.letter}
              onClick={() => setActiveDrive(d.letter)}
              className={cn(
                "rounded-lg border px-2.5 py-2 text-left transition",
                isActive
                  ? "border-mint-500/40 bg-mint-500/[0.07]"
                  : "border-white/[0.06] bg-ink-850/50 hover:border-white/[0.12]"
              )}
            >
              <div className="flex items-center gap-1.5">
                <HardDrive
                  size={12}
                  className={isActive ? "text-mint-400" : "text-mist-500"}
                />
                <span
                  className={cn(
                    "text-[11.5px] font-semibold",
                    isActive ? "text-mist-100" : "text-mist-300"
                  )}
                >
                  {d.label || tt("Диск", "Disk")} {d.letter.replace("\\", "")}
                </span>
                {d.fs && (
                  <span className="ml-auto rounded bg-ink-800 px-1 text-[8.5px] text-mist-500">
                    {d.fs}
                  </span>
                )}
              </div>
              <div className="mt-1.5 h-1 overflow-hidden rounded-full bg-ink-800">
                <div
                  className="h-full rounded-full transition-all duration-500"
                  style={{
                    width: `${pct}%`,
                    background: full ? "#e5534b" : isActive ? "#4c9eea" : "#5d6675",
                  }}
                />
              </div>
              <div className="tabular mt-1 flex justify-between text-[9.5px] text-mist-500">
                <span>{formatBytes(d.total - d.free)} {tt("занято", "used")}</span>
                <span className={full ? "text-rose-400" : "text-mist-400"}>
                  {formatBytes(d.free)} {tt("свободно", "free")}
                </span>
              </div>
            </button>
          );
        })}
      </div>

      {drive && (
        <div className="mb-2 flex items-center gap-2 rounded-lg border border-white/[0.05] bg-ink-900/50 px-2.5 py-1.5 text-[10.5px] text-mist-500">
          <HardDrive size={11} />
          {drive.label || tt("Локальный диск", "Local disk")} {drive.letter} · {tt("используется", "used")}{" "}
          <span className="tabular text-mist-300">{usedPct.toFixed(0)}%</span>
          <span className="tabular ml-auto text-mist-400">
            {formatBytes(used)} / {formatBytes(drive.total)}
          </span>
        </div>
      )}

      {drill.length > 0 && (
        <div className="mb-1.5 flex flex-wrap items-center gap-1 text-[10.5px] text-mist-500">
          <button
            onClick={() => {
              setDrill([]);
              setTree(null);
              if (activeDrive) scan(activeDrive);
            }}
            className="hover:text-mist-200"
          >
            {activeDrive}
          </button>
          {drill.map((d, i) => (
            <span key={d.node.path} className="flex items-center gap-1">
              <ChevronRight size={10} />
              <button
                onClick={() => setDrill(drill.slice(0, i + 1))}
                className="max-w-[160px] truncate hover:text-mist-200"
              >
                {d.node.name}
              </button>
            </span>
          ))}
        </div>
      )}

      {loading ? (
        <div className="flex flex-1 items-center justify-center">
          <div className="flex flex-col items-center gap-3 text-mist-400">
            <Loader2 size={22} className="animate-spin text-mint-400" />
            <span className="text-[11.5px]">
              {tt("Сканирую диск — это может занять минуту…", "Scanning the drive — this can take a minute…")}
            </span>
          </div>
        </div>
      ) : nodes.length === 0 ? (
        <div className="flex flex-1 items-center justify-center text-[12.5px] text-mist-500">
          {tt("Нет данных", "No data")}
        </div>
      ) : (
        <div className="min-h-0 flex-1 space-y-1.5 overflow-y-auto pr-1">
          {nodes.map((n, idx) => {
            const share = (n.size / totalSize) * 100;
            const color = COLORS[idx % COLORS.length];
            const Icon = n.is_dir ? Folder : FileArchive;
            return (
              <div
                key={n.path}
                className="group rounded-lg border border-white/[0.04] bg-ink-850/40 px-3 py-[7px] transition hover:border-white/[0.09]"
              >
                <div className="flex items-center gap-2">
                  <span
                    className="h-2 w-2 shrink-0 rounded-full"
                    style={{ background: color }}
                  />
                  <Tip label={n.path} side="right">
                    <Icon size={11} className="shrink-0 text-mist-500" />
                  </Tip>
                  <button
                    onClick={() => {
                      if (n.is_dir) {
                        openDir(n);
                      } else {
                        api.openFolder(n.path);
                      }
                    }}
                    title={n.is_dir ? tt("Открыть содержимое", "Open contents") : tt("Показать файл", "Show file")}
                    className={cn(
                      "max-w-[62%] truncate text-left text-[12px] text-mist-200",
                      "hover:text-mint-400"
                    )}
                  >
                    {n.name}
                  </button>
                  <span className="tabular ml-auto shrink-0 text-[10.5px] text-mist-400">
                    {formatBytes(n.size)}
                  </span>
                  <span className="tabular w-11 shrink-0 text-right text-[9.5px] text-mist-500">
                    {share.toFixed(1)}%
                  </span>
                  <button
                    onClick={() => api.openFolder(n.path)}
                    className="shrink-0 rounded p-1 text-mist-500 opacity-0 transition hover:text-mist-100 group-hover:opacity-100"
                    title={tt("Открыть в проводнике", "Open in Explorer")}
                  >
                    <FolderOpen size={11} />
                  </button>
                </div>
                <div className="mt-1 h-1 overflow-hidden rounded-full bg-ink-800">
                  <div
                    className="h-full rounded-full transition-all duration-700"
                    style={{ width: `${Math.max(share, 0.6)}%`, background: color }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      )}

      <div className="mt-2 flex items-center gap-2 rounded-lg border border-white/[0.05] bg-ink-900/60 px-3 py-1.5 text-[10.5px] text-mist-500">
        <CornerDownRight size={11} />
        {tt(
          "Нажмите на папку, чтобы провалиться внутрь. Список дисков строится по данным Windows — на другом компьютере подхватятся его собственные тома.",
          "Click a folder to drill into it. The drive list is built from Windows data, so another PC shows its own volumes."
        )}
      </div>
    </div>
  );
}
