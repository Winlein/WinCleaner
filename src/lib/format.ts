import { getLang } from "./i18n";

const UNITS_RU = ["Б", "КБ", "МБ", "ГБ", "ТБ"];
const UNITS_EN = ["B", "KB", "MB", "GB", "TB"];

export function formatBytes(bytes: number, decimals = 1): string {
  const units = getLang() === "ru" ? UNITS_RU : UNITS_EN;
  if (!bytes || bytes <= 0) return `0 ${units[0]}`;
  const i = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1
  );
  const value = bytes / Math.pow(1024, i);
  return `${value.toFixed(i === 0 ? 0 : decimals)} ${units[i]}`;
}

export function formatNumber(n: number): string {
  return new Intl.NumberFormat(getLang() === "ru" ? "ru-RU" : "en-US").format(n);
}
