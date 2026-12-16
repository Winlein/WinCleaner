import { useEffect, useState } from "react";
import { HardDrive, Trash2, ShieldCheck, TrendingUp } from "lucide-react";
import { api, type Summary } from "../lib/api";
import { formatBytes } from "../lib/format";
import { useT } from "../lib/i18n";

function Donut({ percent }: { percent: number }) {
  const size = 132;
  const stroke = 11;
  const r = (size - stroke) / 2;
  const circ = 2 * Math.PI * r;
  const clamped = Math.max(0, Math.min(100, percent));
  const dash = (clamped / 100) * circ;

  return (
    <div className="relative shrink-0" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="-rotate-90">
        <defs>
          <linearGradient id="donutGrad" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="#4ef0bd" />
            <stop offset="55%" stopColor="#2fd6a5" />
            <stop offset="100%" stopColor="#6f7bff" />
          </linearGradient>
        </defs>
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="rgba(255,255,255,0.055)"
          strokeWidth={stroke}
        />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke="url(#donutGrad)"
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={`${dash} ${circ}`}
          className="transition-all duration-700 ease-out"
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center">
        <span className="tabular text-[26px] font-semibold leading-none text-mist-100">
          {clamped.toFixed(0)}
          <span className="text-[13px] text-mist-400">%</span>
        </span>
        <span className="mt-1 text-[9.5px] uppercase tracking-wider text-mist-500">
          занято
        </span>
      </div>
    </div>
  );
}

function Stat({
  icon: Icon,
  label,
  value,
  sub,
  tone,
}: {
  icon: typeof HardDrive;
  label: string;
  value: string;
  sub?: string;
  tone: "mint" | "iris" | "amber";
}) {
  const tones = {
    mint: "border-mint-500/15 from-mint-500/[0.08] text-mint-400",
    iris: "border-iris-500/15 from-iris-500/[0.08] text-iris-400",
    amber: "border-amber-500/15 from-amber-500/[0.08] text-amber-500",
  }[tone];

  return (
    <div
      className={`flex flex-col justify-between rounded-xl border bg-gradient-to-b to-transparent p-3 ${tones}`}
    >
      <div className="flex items-center gap-1.5">
        <Icon size={11} className="opacity-90" />
        <span className="text-[9.5px] uppercase tracking-[0.13em] opacity-80">
          {label}
        </span>
      </div>
      <div className="mt-1.5">
        <div className="tabular text-[17px] font-semibold leading-none text-mist-100">
          {value}
        </div>
        {sub && <div className="mt-1 text-[9.5px] text-mist-500">{sub}</div>}
      </div>
    </div>
  );
}

export default function Dashboard({
  junkTotal,
  junkCount,
}: {
  junkTotal: number;
  junkCount: number;
}) {
  const [summary, setSummary] = useState<Summary | null>(null);
  const t = useT();

  useEffect(() => {
    let alive = true;
    const load = () => {
      // A hidden tab is still mounted, so skip the IPC instead of polling for
      // a card nobody is looking at.
      if (document.hidden) return;
      api
        .summary()
        .then((s) => {
          if (alive) setSummary(s);
        })
        .catch(() => {
          /* disk info unavailable — leave the card at zero */
        });
    };
    load();
    const timer = setInterval(load, 10000);
    return () => {
      alive = false;
      clearInterval(timer);
    };
  }, []);

  const free = summary?.free ?? 0;
  const used = summary?.used ?? 0;
  const total = summary?.total ?? 0;

  return (
    <div className="animate-rise grid grid-cols-5 gap-3">
      {/* disk */}
      <div className="col-span-2 flex items-center gap-4 rounded-xl border border-white/[0.06] bg-ink-850/60 p-3.5">
        <Donut percent={summary?.percent_used ?? 0} />
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5 text-[9.5px] uppercase tracking-[0.13em] text-mist-500">
            <HardDrive size={10} />
            {t("системный диск", "system disk")}
          </div>
          <div className="tabular mt-1 text-[15px] font-semibold leading-tight text-mist-100">
            {formatBytes(free)}
          </div>
          <div className="text-[10px] text-mist-500">
            {t("свободно из", "free of")} {formatBytes(total)}
          </div>

          <div className="mt-2.5 h-1.5 overflow-hidden rounded-full bg-ink-700">
            <div
              className="h-full rounded-full bg-gradient-to-r from-mint-400 to-iris-500 transition-all duration-700"
              style={{ width: `${summary?.percent_used ?? 0}%` }}
            />
          </div>
          <div className="tabular mt-1.5 flex justify-between text-[9.5px] text-mist-500">
            <span>
              {t("занято", "used")} {formatBytes(used)}
            </span>
            <span className="text-mist-400">
              {t("свободно", "free")} {formatBytes(free)}
            </span>
          </div>
        </div>
      </div>

      {/* stats */}
      <div className="col-span-3 grid grid-cols-2 gap-3">
        <Stat
          icon={Trash2}
          label={t("можно освободить", "can be freed")}
          value={formatBytes(junkTotal)}
          sub={`${junkCount} ${t("элементов", "items")}`}
          tone="mint"
        />
        <Stat
          icon={ShieldCheck}
          label={t("безопасно", "safe")}
          value={t("предпросмотр", "preview")}
          sub={t("сначала проверка, потом удаление", "check first, delete after")}
          tone="iris"
        />
        <Stat
          icon={TrendingUp}
          label={t("рост кешей", "cache growth")}
          value={total ? `${((junkTotal / total) * 100).toFixed(2)}%` : "—"}
          sub={t("от объёма диска", "of the disk size")}
          tone="amber"
        />
        <div className="rounded-xl border border-white/[0.05] bg-ink-850/40 p-3">
          <div className="text-[9.5px] uppercase tracking-[0.13em] text-mist-500">
            {t("совет", "tip")}
          </div>
          <p className="mt-1.5 text-[10.5px] leading-snug text-mist-400">
            {t(
              "Закрой браузеры перед чисткой — занятые файлы останутся в списке.",
              "Close browsers before cleaning — files in use will stay in the list."
            )}
          </p>
        </div>
      </div>
    </div>
  );
}
