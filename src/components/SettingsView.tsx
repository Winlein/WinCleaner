import { useEffect, useState } from "react";
import {
  ShieldCheck,
  Plus,
  Trash2,
  FolderOpen,
  ExternalLink,
  Loader2,
  AlertTriangle,
  CheckCircle2,
  FileText,
  RefreshCw,
  Download,
  ArrowUpCircle,
} from "lucide-react";
import { api, type ExceptionEntry, type UpdateInfo } from "../lib/api";
import { cn } from "../lib/cn";
import { useT } from "../lib/i18n";
import { openExternal } from "../lib/links";
import { Tip, InfoDot } from "./Tip";

export default function SettingsView() {
  const t = useT();
  const [list, setList] = useState<ExceptionEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const [error, setError] = useState<string | null>(null);

  // update check
  const [manifest, setManifest] = useState("");
  const [checking, setChecking] = useState(false);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [savingUrl, setSavingUrl] = useState(false);

  async function load() {
    setLoading(true);
    try {
      setList(await api.listExceptions());
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    load();
    api
      .updateManifest()
      .then(setManifest)
      .catch(() => {});
  }, []);

  async function saveManifest() {
    setSavingUrl(true);
    setUpdateError(null);
    try {
      await api.setUpdateManifest(manifest);
      setUpdate(null);
    } catch (e) {
      setUpdateError(String(e));
    } finally {
      setSavingUrl(false);
    }
  }

  async function checkUpdates() {
    setChecking(true);
    setUpdateError(null);
    setUpdate(null);
    try {
      setUpdate(await api.checkUpdate());
    } catch (e) {
      setUpdateError(String(e));
    } finally {
      setChecking(false);
    }
  }

  async function add() {
    const value = draft.trim();
    if (!value) return;
    setBusy("add");
    setError(null);
    try {
      await api.addException(value);
      setDraft("");
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  async function remove(raw: string) {
    setBusy(raw);
    setError(null);
    try {
      await api.removeException(raw);
      await load();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex items-start justify-between pb-2.5">
        <div>
          <h2 className="flex items-center gap-1.5 text-[14px] font-semibold text-mist-100">
            {t("Настройки", "Settings")}
            <InfoDot
              text={t(
                "Пути из списка исключений не удаляются никогда — ни при чистке, ни при поиске остатков.",
                "Paths in the exception list are never deleted — not by cleanup, not by the leftover search."
              )}
            />
          </h2>
          <p className="text-[10.5px] text-mist-400">
            {t(
              "Что программа не должна трогать",
              "What the app must never touch"
            )}
          </p>
        </div>
        <button
          onClick={load}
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
      </div>

      {error && (
        <div className="mb-2 flex items-start gap-2 rounded-lg border border-rose-500/20 bg-rose-500/[0.07] px-3 py-2 text-[11px] text-rose-400">
          <AlertTriangle size={12} className="mt-[1px] shrink-0" />
          <span className="break-all">{error}</span>
        </div>
      )}

      <div className="min-h-0 flex-1 space-y-2 overflow-y-auto pr-1">
        <div className="rounded-lg border border-white/[0.06] bg-ink-850/50 p-3">
          <div className="flex items-center gap-2">
            <ShieldCheck size={13} className="text-mint-400" />
            <span className="text-[12px] font-semibold text-mist-100">
              {t("Исключения", "Exceptions")}
            </span>
            <span className="tabular rounded bg-ink-800 px-1.5 text-[9.5px] text-mist-500">
              {list.length}
            </span>
          </div>
          <p className="mt-1 text-[10.5px] leading-snug text-mist-500">
            {t(
              "Добавьте папки, которые нельзя удалять. Поддерживаются переменные вроде %USERPROFILE%.",
              "Add folders that must not be deleted. Variables like %USERPROFILE% are supported."
            )}
          </p>

          <div className="mt-2 flex gap-1.5">
            <input
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") add();
              }}
              placeholder={t(
                "D:\\Мои проекты или %USERPROFILE%\\Documents",
                "D:\\My projects or %USERPROFILE%\\Documents"
              )}
              className="min-w-0 flex-1 rounded-md border border-white/[0.08] bg-ink-900/70 px-2 py-1.5 font-mono text-[11px] text-mist-200 outline-none transition placeholder:font-sans placeholder:text-mist-600 focus:border-mint-500/40"
            />
            <button
              onClick={add}
              disabled={busy === "add" || !draft.trim()}
              className="flex shrink-0 items-center gap-1 rounded-md border border-mint-500/30 bg-mint-500/[0.08] px-2.5 py-1.5 text-[11px] font-medium text-mint-400 transition hover:bg-mint-500/[0.15] disabled:opacity-50"
            >
              {busy === "add" ? (
                <Loader2 size={11} className="animate-spin" />
              ) : (
                <Plus size={11} />
              )}
              {t("Добавить", "Add")}
            </button>
          </div>

          <div className="mt-2 space-y-1">
            {list.length === 0 && !loading && (
              <div className="rounded-md border border-dashed border-white/[0.08] px-2.5 py-3 text-center text-[10.5px] text-mist-600">
                {t("Список пуст", "The list is empty")}
              </div>
            )}
            {list.map((e) => (
              <div
                key={e.raw}
                className="flex items-center gap-2 rounded-md border border-white/[0.06] bg-ink-900/50 px-2.5 py-1.5"
              >
                <span
                  className={cn(
                    "flex h-5 w-5 shrink-0 items-center justify-center rounded",
                    e.exists
                      ? "bg-mint-500/10 text-mint-400"
                      : "bg-amber-500/10 text-amber-500"
                  )}
                >
                  {e.exists ? (
                    <CheckCircle2 size={11} />
                  ) : (
                    <AlertTriangle size={11} />
                  )}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate font-mono text-[10.5px] text-mist-200">
                    {e.raw}
                  </span>
                  <span className="block truncate text-[9px] text-mist-600">
                    {e.exists
                      ? e.resolved
                      : t("папки нет на диске", "not found on disk")}
                  </span>
                </span>
                <Tip
                  label={t("Открыть в проводнике", "Open in Explorer")}
                  side="top"
                >
                  <button
                    onClick={() => api.openFolder(e.resolved || e.raw)}
                    disabled={!e.exists}
                    className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-mist-500 transition hover:bg-ink-800 hover:text-mist-200 disabled:opacity-30"
                  >
                    <FolderOpen size={11} />
                  </button>
                </Tip>
                <Tip label={t("Убрать из списка", "Remove from the list")} side="top">
                  <button
                    onClick={() => remove(e.raw)}
                    disabled={busy === e.raw}
                    className="flex h-6 w-6 shrink-0 items-center justify-center rounded text-mist-500 transition hover:bg-rose-500/10 hover:text-rose-400 disabled:opacity-50"
                  >
                    {busy === e.raw ? (
                      <Loader2 size={11} className="animate-spin" />
                    ) : (
                      <Trash2 size={11} />
                    )}
                  </button>
                </Tip>
              </div>
            ))}
          </div>

          <button
            onClick={() => api.editExceptionsFile()}
            className="mt-2 flex items-center gap-1.5 text-[10px] text-mist-500 transition hover:text-mist-300"
          >
            <FileText size={10} />
            {t("Открыть файл исключений", "Open the exceptions file")}
            <ExternalLink size={9} />
          </button>
        </div>

        <div className="rounded-lg border border-white/[0.06] bg-ink-850/50 p-3">
          <div className="flex items-center gap-2">
            <ArrowUpCircle size={13} className="text-iris-400" />
            <span className="text-[12px] font-semibold text-mist-100">
              {t("Обновления", "Updates")}
            </span>
            <InfoDot
              text={t(
                "Программа сама не ходит в интернет. Укажите адрес JSON-файла с информацией о новой версии — и кнопка «Проверить» будет его читать.",
                "The app never goes online on its own. Point it at a JSON manifest describing the newest version, and the Check button will read it."
              )}
            />
          </div>
          <p className="mt-1 text-[10.5px] leading-snug text-mist-500">
            {t(
              "Пока адрес не задан, проверка выключена.",
              "While no address is set, checking is disabled."
            )}
          </p>

          <div className="mt-2 flex gap-1.5">
            <input
              value={manifest}
              onChange={(e) => setManifest(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") saveManifest();
              }}
              placeholder="https://example.com/wincleaner.json"
              className="min-w-0 flex-1 rounded-md border border-white/[0.08] bg-ink-900/70 px-2 py-1.5 font-mono text-[11px] text-mist-200 outline-none transition placeholder:font-sans placeholder:text-mist-600 focus:border-mint-500/40"
            />
            <button
              onClick={saveManifest}
              disabled={savingUrl}
              className="flex shrink-0 items-center gap-1 rounded-md border border-white/[0.08] bg-ink-800/70 px-2.5 py-1.5 text-[11px] font-medium text-mist-300 transition hover:border-white/15 hover:text-mist-100 disabled:opacity-50"
            >
              {savingUrl ? (
                <Loader2 size={11} className="animate-spin" />
              ) : (
                <CheckCircle2 size={11} />
              )}
              {t("Сохранить", "Save")}
            </button>
            <button
              onClick={checkUpdates}
              disabled={checking || !manifest.trim()}
              className="flex shrink-0 items-center gap-1 rounded-md border border-mint-500/30 bg-mint-500/[0.08] px-2.5 py-1.5 text-[11px] font-medium text-mint-400 transition hover:bg-mint-500/[0.15] disabled:opacity-50"
            >
              {checking ? (
                <Loader2 size={11} className="animate-spin" />
              ) : (
                <RefreshCw size={11} />
              )}
              {t("Проверить", "Check")}
            </button>
          </div>

          {updateError && (
            <div className="mt-2 flex items-start gap-2 rounded-md border border-amber-500/20 bg-amber-500/[0.07] px-2.5 py-1.5 text-[10.5px] text-amber-500">
              <AlertTriangle size={11} className="mt-[1px] shrink-0" />
              <span className="break-all">{updateError}</span>
            </div>
          )}

          {update && (
            <div
              className={cn(
                "mt-2 rounded-md border px-2.5 py-2",
                update.available
                  ? "border-mint-500/25 bg-mint-500/[0.07]"
                  : "border-white/[0.07] bg-ink-900/50"
              )}
            >
              {update.available ? (
                <>
                  <div className="flex items-center gap-1.5 text-[11.5px] font-semibold text-mint-400">
                    <ArrowUpCircle size={12} />
                    {t(
                      `Доступна версия ${update.latest}`,
                      `Version ${update.latest} is available`
                    )}
                  </div>
                  <div className="mt-0.5 text-[10px] text-mist-500">
                    {t(
                      `У вас ${update.current}`,
                      `You have ${update.current}`
                    )}
                  </div>
                  {update.notes && (
                    <p className="mt-1 whitespace-pre-line text-[10.5px] leading-snug text-mist-400">
                      {update.notes}
                    </p>
                  )}
                  {update.url && (
                    <button
                      onClick={() => openExternal(update.url)}
                      className="mt-1.5 flex items-center gap-1.5 rounded-md border border-mint-500/30 bg-mint-500/[0.1] px-2.5 py-1 text-[10.5px] font-medium text-mint-400 transition hover:bg-mint-500/[0.18]"
                    >
                      <Download size={10} />
                      {t("Скачать установщик", "Download the installer")}
                      <ExternalLink size={9} />
                    </button>
                  )}
                </>
              ) : (
                <div className="flex items-center gap-1.5 text-[11px] text-mist-400">
                  <CheckCircle2 size={12} className="text-mint-400" />
                  {t(
                    `У вас последняя версия (${update.current})`,
                    `You are up to date (${update.current})`
                  )}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
