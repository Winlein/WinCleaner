import { Activity, Cpu, MemoryStick, Clock, Layers } from "lucide-react";
import { useLiveStats, formatUptime } from "../lib/live";
import { Tip } from "./Tip";
import { cn } from "../lib/cn";
import { useT } from "../lib/i18n";

/** Draws the last 40 CPU samples as a filled sparkline. */
function Spark({ data, color }: { data: number[]; color: string }) {
  // Always render the same box, even before the first samples arrive —
  // otherwise the whole panel grows a few pixels and the tab jumps.
  return (
    <div className="h-7 w-14 shrink-0">
      {data.length >= 2 && (
        <svg
          viewBox="0 0 100 100"
          preserveAspectRatio="none"
          className="h-full w-full overflow-visible"
        >
          {(() => {
            const max = Math.max(20, ...data);
            const step = 100 / (data.length - 1);
            const pts = data.map((v, i) => {
              const x = i * step;
              const y = 100 - Math.min(100, (v / max) * 100);
              return `${x.toFixed(2)},${y.toFixed(2)}`;
            });
            return (
              <>
                <polygon
                  points={`0,100 ${pts.join(" ")} 100,100`}
                  fill={color}
                  opacity="0.14"
                />
                <polyline
                  points={pts.join(" ")}
                  fill="none"
                  stroke={color}
                  strokeWidth="1.6"
                  strokeLinejoin="round"
                  vectorEffect="non-scaling-stroke"
                />
              </>
            );
          })()}
        </svg>
      )}
    </div>
  );
}

function Metric({
  icon: Icon,
  label,
  value,
  sub,
  percent,
  color,
  spark,
  hint,
}: {
  icon: typeof Cpu;
  label: string;
  value: string;
  sub?: string;
  percent?: number;
  color: string;
  spark?: number[];
  hint: string;
}) {
  return (
    <Tip label={hint} side="bottom" className="min-w-0">
      <div className="flex h-[38px] w-full min-w-0 items-center gap-2 overflow-hidden rounded-lg border border-white/[0.06] bg-ink-850/70 px-2 transition hover:border-white/[0.12]">
        <div
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded"
          style={{ background: `${color}1f`, color }}
        >
          <Icon size={11} />
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-baseline gap-1">
            <span className="tabular whitespace-nowrap text-[13px] font-semibold leading-none text-mist-100">
              {value}
            </span>
            {sub && (
              <span className="truncate text-[9px] leading-none text-mist-500">
                {sub}
              </span>
            )}
          </div>
          <div className="mt-[2px] whitespace-nowrap text-[8.5px] uppercase tracking-[0.09em] text-mist-500">
            {label}
          </div>
        </div>
        {percent !== undefined && !spark && (
          <div className="h-1 w-8 shrink-0 overflow-hidden rounded-full bg-ink-700">
            <div
              className="h-full rounded-full transition-all duration-500"
              style={{
                width: `${Math.min(100, Math.max(0, percent))}%`,
                background: color,
              }}
            />
          </div>
        )}
        {spark && <Spark data={spark} color={color} />}
      </div>
    </Tip>
  );
}

/**
 * Real-time system strip: CPU, RAM, uptime, processes.
 * Sampling pauses when the window is hidden.
 */
export default function LivePanel({ enabled = true }: { enabled?: boolean }) {
  const { stats, history } = useLiveStats(enabled);
  const t = useT();

  const cpu = stats?.cpu_percent ?? 0;
  const ramPct = stats?.ram_percent ?? 0;
  const cpuColor = cpu > 85 ? "#e5534b" : cpu > 55 ? "#e0a13a" : "#4c9eea";

  return (
    <div className="animate-rise flex h-[46px] items-center gap-2 overflow-hidden">
      <div className="flex w-[46px] shrink-0 flex-col items-center gap-1 text-[8.5px] uppercase tracking-[0.1em] text-mist-500">
        <span
          className={cn(
            "h-1.5 w-1.5 rounded-full",
            stats ? "animate-pulse bg-mint-400" : "bg-ink-600"
          )}
        />
        {t("live", "live")}
      </div>

      <div className="grid h-full min-w-0 flex-1 grid-cols-4 gap-2">
        <Metric
          icon={Activity}
          label="CPU"
          value={`${cpu.toFixed(0)}%`}
          color={cpuColor}
          spark={history}
          hint={t(
            "Загрузка процессора, обновляется раз в секунду. График — последние 40 замеров.",
            "Processor load, updated every second. The graph shows the last 40 samples."
          )}
        />
        <Metric
          icon={MemoryStick}
          label={t("ОЗУ", "RAM")}
          value={`${ramPct.toFixed(0)}%`}
          sub={
            stats
              ? `${(stats.ram_used / 1024 ** 3).toFixed(1)} / ${(
                  stats.ram_total / 1024 ** 3
                ).toFixed(0)} ${t("ГБ", "GB")}`
              : "— / —"
          }
          percent={ramPct}
          color={ramPct > 88 ? "#e5534b" : "#9d7bea"}
          hint={t(
            "Использованная оперативная память из общей. Высокое значение при закрытых программах — повод посмотреть автозагрузку.",
            "Memory in use out of the total. A high figure with no programs open is a reason to check startup."
          )}
        />
        <Metric
          icon={Clock}
          label={t("Аптайм", "Uptime")}
          value={formatUptime(stats?.uptime_secs ?? 0, t)}
          color="#4c9eea"
          hint={t(
            "Сколько система работает без перезагрузки. Долгий аптайм замедляет Windows — помогает перезапуск.",
            "How long the system has run without a reboot. A long uptime slows Windows down — a restart helps."
          )}
        />
        <Metric
          icon={Layers}
          label={t("Процессы", "Processes")}
          value={stats ? String(stats.process_count) : "—"}
          color="#86909f"
          hint={t(
            "Количество запущенных процессов. Растёт со временем у всех программ — это нормально.",
            "Number of running processes. It grows over time for every program — that is normal."
          )}
        />
      </div>
    </div>
  );
}
