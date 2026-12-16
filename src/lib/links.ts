import { openUrl } from "@tauri-apps/plugin-opener";

/**
 * Opens a link in the user's default browser.
 * Inside a WebView a plain <a target="_blank"> does not work, so every
 * external link has to go through the opener plugin.
 */
export async function openExternal(url: string): Promise<void> {
  try {
    await openUrl(url);
  } catch {
    // last resort: let the webview try
    window.open(url, "_blank");
  }
}

/**
 * Copies text to the clipboard. WebView2 exposes the async clipboard API,
 * but it can be unavailable, so there is a manual fallback.
 */
export async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // fall through to the legacy path
  }

  try {
    const ta = document.createElement("textarea");
    ta.value = text;
    ta.setAttribute("readonly", "");
    ta.style.position = "fixed";
    ta.style.opacity = "0";
    ta.style.pointerEvents = "none";
    document.body.appendChild(ta);
    ta.select();
    ta.setSelectionRange(0, text.length);
    const ok = document.execCommand("copy");
    document.body.removeChild(ta);
    return ok;
  } catch {
    return false;
  }
}
