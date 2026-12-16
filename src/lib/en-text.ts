/**
 * English text for strings that originate in Rust: tweak titles/descriptions,
 * catalogue notes and the guide steps. Kept in one place so translating does
 * not require touching 15 tweaks and 45 apps inside the backend.
 */
import type { Lang } from "./i18n";

type TweakEn = { title: string; category: string; why: string; gain: string };

export const TWEAK_CATEGORY_EN: Record<string, string> = {
  Питание: "Power",
  Периферия: "Peripherals",
  Графика: "Graphics",
  Система: "System",
  Сеть: "Network",
  Игры: "Games",
  "Windows 11": "Windows 11",
};

export const TWEAKS_EN: Record<string, TweakEn> = {
  "power-scheme": {
    title: "Power plan: Ultimate Performance",
    category: "Power",
    why: "The Balanced plan lowers CPU/PCIe clocks at idle and does not always ramp back up fast enough in games.",
    gain: "Steady CPU boost, fewer 1% low drops",
  },
  "power-pcie-aspm": {
    title: "PCIe: disable link power saving (ASPM Off)",
    category: "Power",
    why: "Power saving on the PCIe link adds micro-latency to the GPU and NVMe.",
    gain: "Smoother frametime, snappier GPU and SSD",
  },
  "power-usb-suspend": {
    title: "USB: disable selective suspend",
    category: "Power",
    why: "Windows may put USB ports to sleep, which makes the mouse, keyboard and headset stutter.",
    gain: "No input dropouts, stable device polling",
  },
  "power-hdd-sleep": {
    title: "Do not spin down the hard drive on a timer",
    category: "Power",
    why: "If games live on an HDD, parking the spindle costs 1–3 seconds of stalling.",
    gain: "No stalls while loading assets",
  },
  "power-unlock-settings": {
    title: "Show hidden power settings",
    category: "Power",
    why: "Windows hides most power settings in Control Panel. Setting Attributes=2 makes them visible.",
    gain: "Access to PCIe ASPM, USB power, cooling policy and other hidden options",
  },
  "mouse-throttle": {
    title: "Remove the mouse polling rate limit",
    category: "Peripherals",
    why: "RawMouseThrottleDuration caps how many times per second Windows accepts packets from the mouse.",
    gain: "The full 125/500/1000 Hz polling rate reaches the game",
  },
  "gpu-hags": {
    title: "Hardware-accelerated GPU scheduling (HAGS)",
    category: "Graphics",
    why: "The hardware GPU scheduler lowers load on the render thread. Required for Reflex and Frame Generation.",
    gain: "Slightly higher FPS and less CPU load",
  },
  "gpu-fullscreen-opt": {
    title: "Fullscreen optimization: exclusive mode",
    category: "Graphics",
    why: "The FSE flag pushes games into true exclusive fullscreen, bypassing the DWM compositor.",
    gain: "Lower input lag in fullscreen games",
  },
  "mmcss-games": {
    title: "MMCSS “Games” profile",
    category: "System",
    why: "By default Windows gives games a medium GPU thread priority.",
    gain: "Steadier frames, less competition with background work",
  },
  "mmcss-responsiveness": {
    title: "SystemResponsiveness = 10",
    category: "System",
    why: "Windows reserves 20% of the CPU for background multimedia services — unnecessary on a gaming PC.",
    gain: "More CPU for the game thread",
  },
  "net-throttling": {
    title: "Disable multimedia network throttling",
    category: "Network",
    why: "NetworkThrottlingIndex limits packets to roughly 10 000/s while media is playing.",
    gain: "Steadier ping and less packet loss",
  },
  "game-dvr": {
    title: "Background recording (Game DVR) off",
    category: "Games",
    why: "The capture service keeps a memory buffer and adds extra DPC work on every frame.",
    gain: "Less memory and fewer micro-stutters; +1–3% FPS",
  },
  "copilot-off": {
    title: "Copilot disabled",
    category: "Windows 11",
    why: "The built-in assistant keeps background processes and network connections alive.",
    gain: "One background process and its traffic gone",
  },
  "web-search-off": {
    title: "Search without web results (Bing)",
    category: "Windows 11",
    why: "Every Start menu query goes online, which makes search laggy and wastes traffic.",
    gain: "Instant local search",
  },
  "suggestions-off": {
    title: "Disable tips and “recommended” content",
    category: "Windows 11",
    why: "ContentDeliveryManager silently downloads and installs advertising apps in the background.",
    gain: "Less background activity and clutter",
  },
};

/** Status lines contain live values, so they are translated by pattern. */
const DETAIL_RULES: [RegExp, string | ((m: RegExpMatchArray) => string)][] = [
  [/^Максимальная производительность$/, "Ultimate Performance"],
  [/^Высокая производительность — можно выше$/, "High performance — can go higher"],
  [/^Не удалось определить схему$/, "Could not detect the scheme"],
  [/^Активна схема (.+)$/, (m) => `Active scheme ${m[1]}`],
  [/^Выключено \(Off\)$/, "Off"],
  [/^Включено \(значение (.+)\)$/, (m) => `On (value ${m[1]})`],
  [/^Настройка недоступна в схеме$/, "Setting unavailable in this scheme"],
  [/^Включено — порты могут уходить в сон$/, "On — ports may go to sleep"],
  [/^Настройка недоступна$/, "Setting unavailable"],
  [/^Никогда не отключать$/, "Never spin down"],
  [/^Диск засыпает через (.+) сек$/, (m) => `Disk sleeps after ${m[1]} s`],
  [/^Настройки питания недоступны$/, "Power settings unavailable"],
  [/^Все настройки уже видны$/, "All settings are already visible"],
  [/^(\d+) из (\d+) скрыты$/, (m) => `${m[1]} of ${m[2]} hidden`],
  [/^Троттлинг выключен \(ограничения нет\)$/, "Throttling off (no limit)"],
  [
    /^Ограничение (\d+) мс между пакетами \(~(\d+) Гц\)$/,
    (m) => `Limit of ${m[1]} ms between packets (~${m[2]} Hz)`,
  ],
  [/^Значение по умолчанию — ограничения нет$/, "Default value — no limit"],
  [/^Выключено \(HwSchMode=(.+)\)$/, (m) => `Off (HwSchMode=${m[1]})`],
  [/^Не настроено \(по умолчанию выкл\.\)$/, "Not configured (off by default)"],
  [/^Эксклюзивный fullscreen включён$/, "Exclusive fullscreen enabled"],
  [/^Используются оконные оптимизации \(FSO\)$/, "Windowed optimizations (FSO) in use"],
  [/^Профиль Games не настроен$/, "Games profile not configured"],
  [/^(.+)% уходит фоновым службам$/, (m) => `${m[1]}% reserved for background services`],
  [
    /^(.+)% \(по умолчанию\) уходит фоновым службам$/,
    (m) => `${m[1]}% (default) reserved for background services`,
  ],
  [/^Отключён$/, "Disabled"],
  [/^Ограничение (\d+) пакетов\/с$/, (m) => `Limited to ${m[1]} packets/s`],
  [/^Ограничение (\d+) пакетов\/с \(по умолчанию\)$/, (m) => `Limited to ${m[1]} packets/s (default)`],
  [/^Фоновая запись активна$/, "Background recording is active"],
  [/^Выключено$/, "Off"],
  [/^Выключен$/, "Off"],
  [/^Включено$/, "On"],
  [/^Активен$/, "Active"],
  [/^Только локальные результаты$/, "Local results only"],
  [/^Поиск ходит в интернет$/, "Search goes online"],
  [/^Windows подкидывает приложения и советы$/, "Windows suggests apps and tips"],
];

export function localizeTweakDetail(detail: string, lang: Lang): string {
  if (lang !== "en") return detail;
  for (const [re, out] of DETAIL_RULES) {
    const m = detail.match(re);
    if (m) return typeof out === "string" ? out : out(m);
  }
  return detail;
}

/** Guide steps from the Install tab. */
type GuideEn = { title: string; desc: string; category: string };

export const GUIDE_EN: Record<string, GuideEn> = {
  chrome: {
    title: "Google Chrome",
    category: "Start here",
    desc: "Opens the official Chrome installer. Afterwards, remove Edge from startup — there is no reason to keep two browsers running.",
  },
  discord: {
    title: "Discord",
    category: "Start here",
    desc: "Voice chat for gaming. Official download page.",
  },
  teamspeak: {
    title: "TeamSpeak 3",
    category: "Start here",
    desc: "Low-latency voice chat with your own servers. Opens the client download page.",
  },
  "7zip": {
    title: "7-Zip 25.01",
    category: "Utilities",
    desc: "Opens almost any archive format. Register it in “Open with” for .7z, .rar and .zip.",
  },
  autoruns: {
    title: "Sysinternals Autoruns",
    category: "Diagnostics",
    desc: "Shows absolutely everything that starts with the system: services, tasks, Explorer extensions, drivers. More thorough than any startup tab — use it to hunt hidden autostarts.",
  },
  "nvidia-panel": {
    title: "NVIDIA Control Panel",
    category: "Graphics card",
    desc: "Opens the driver control panel. If it refuses to start, the driver is not installed correctly — install the driver below first.",
  },
  "nvidia-driver": {
    title: "NVIDIA driver",
    category: "Graphics card",
    desc: "Official driver search. Pick your model, download it and install with “Perform a clean installation” ticked.",
  },
  "amd-driver": {
    title: "AMD driver",
    category: "Graphics card",
    desc: "Official AMD support page. Auto-detect finds your card and suggests the right package.",
  },
  "intel-driver": {
    title: "Intel driver",
    category: "Graphics card",
    desc: "Intel Download Center: graphics drivers, chipset, Wi-Fi and Bluetooth for Intel cards.",
  },
  ddu: {
    title: "DDU — clean driver removal",
    category: "Graphics card",
    desc: "Display Driver Uninstaller wipes every trace of the GPU driver if an update left you with artifacts or a black screen. Run it in Safe Mode after downloading the new driver.",
  },
  "nvidia-inspector": {
    title: "NVIDIA Profile Inspector",
    category: "Graphics card",
    desc: "Fine-tunes NVIDIA driver profiles: anti-aliasing, vsync, frame limits per game. Portable, nothing to install.",
  },
  afterburner: {
    title: "MSI Afterburner 4.6.7 beta",
    category: "Graphics card",
    desc: "GPU overclocking and monitoring with an FPS overlay. Works with cards from any vendor, not just MSI.",
  },
};

/** Short notes shown under catalogue entries. */
export const APP_NOTE_EN: Record<string, string> = {
  "Google.Chrome": "The most popular browser",
  "Mozilla.Firefox": "Independent browser",
  "Brave.Brave": "Built-in ad blocker",
  "Opera.Opera": "Fast browser with a VPN",
  "Yandex.Browser": "Popular in the CIS",
  "Discord.Discord": "Voice chat for gaming",
  "Telegram.TelegramDesktop": "Messenger",
  "WhatsApp.WhatsApp": "Messenger for desktop",
  "Zoom.Zoom": "Video meetings",
  "VideoLAN.VLC": "Plays any video",
  "Spotify.Spotify": "Music",
  "AIMP.AIMP": "Lightweight audio player",
  "OBSStudio.OBSStudio": "Recording and streaming",
  "HandBrake.HandBrake": "Video converter",
  "7zip.7zip": "Archiver that opens everything",
  "RARLab.WinRAR": "The classic archiver",
  "Notepad++.Notepad++": "Text editor",
  "ShareX.ShareX": "Screenshots and screen recording",
  "qBittorrent.qBittorrent": "No ads",
  "CrystalDewWorld.CrystalDiskInfo": "Disk health (SMART)",
  "Microsoft.PowerToys": "Small conveniences from Microsoft",
  "Rufus.Rufus": "Bootable USB drives",
  "Ventoy.Ventoy": "Multi-boot USB drive",
  "voidtools.Everything": "Instant file search",
  "JAMSoftware.TreeSize.Free": "Shows what fills your disk",
  "Valve.Steam": "Game library",
  "EpicGames.EpicGamesLauncher": "Free game giveaways",
  "GOG.Galaxy": "DRM-free games",
  "Ubisoft.Connect": "Ubisoft launcher",
  "EA.EADesktop": "EA launcher",
  "Blizzard.BattleNet": "Blizzard",
  "Microsoft.VisualStudioCode": "Code editor",
  "Git.Git": "Version control",
  "OpenJS.NodeJS.LTS": "JavaScript runtime",
  "Python.Python.3.12": "Programming language",
  "Docker.DockerDesktop": "Containers",
  "JetBrains.Toolbox": "JetBrains IDEs",
  "GIMP.GIMP": "Free photo editor",
  "Krita.Krita": "Digital painting",
  "BlenderFoundation.Blender": "3D modelling",
  "Inkscape.Inkscape": "Vector graphics",
  "Microsoft.VCRedist.2015+.x64": "Needed by almost every game",
  "Microsoft.VCRedist.2015+.x86": "For 32-bit games",
  "Microsoft.DotNet.DesktopRuntime.8": "For .NET applications",
  "Microsoft.DotNet.DesktopRuntime.6": "For older applications",
  "Microsoft.EdgeWebView2Runtime": "Embedded browser for apps",
};
