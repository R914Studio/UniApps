// An academy's look, from its three colours (main, second, accent):
//  dark     — deep shades of the main colour, the accent for what's active;
//  light    — white and pale tints, the side menu in the main colour, the
//             accent darkened enough to read on white;
//  coloured — the page in the main colour itself.
// The result is a set of CSS variables (styles.css uses them everywhere).
import { useEffect } from "react";
import { fontStack } from "./fonts";

export type Look = "dark" | "light" | "colored";
export const LOOKS: Look[] = ["dark", "light", "colored"];
export type Colours = { primary: string; secondary?: string; accent: string };

type RGB = [number, number, number];
const rgb = (hex: string): RGB => {
  const n = parseInt(hex.replace("#", "").padEnd(6, "0").slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};
const hex = ([r, g, b]: RGB) => "#" + [r, g, b].map((c) => Math.round(Math.max(0, Math.min(255, c))).toString(16).padStart(2, "0")).join("");
/** `a` moved toward `b` by `t` (0–1). */
export const mix = (a: string, b: string, t: number) => {
  const [x, y] = [rgb(a), rgb(b)];
  return hex([0, 1, 2].map((i) => x[i] + (y[i] - x[i]) * t) as RGB);
};
const lum = (c: string) => {
  const [r, g, b] = rgb(c).map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
export const contrast = (a: string, b: string) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};
/** `fg`, lightened or darkened (whichever way reads better on `bg`) until it reaches `ratio`. */
export function readable(fg: string, bg: string, ratio: number): string {
  if (contrast(fg, bg) >= ratio) return fg;
  const toward = lum(bg) > 0.18 ? "#000000" : "#ffffff";
  for (let t = 0.05; t <= 1; t += 0.05) {
    const c = mix(fg, toward, t);
    if (contrast(c, bg) >= ratio) return c;
  }
  return toward;
}
const onColour = (bg: string) => (contrast("#ffffff", bg) >= contrast("#10130f", bg) ? "#ffffff" : "#10130f");
const alpha = (c: string, a: number) => {
  const [r, g, b] = rgb(c);
  return `rgba(${r},${g},${b},${a})`;
};

/** The CSS variables of a look. */
export function themeVars(c: Colours, look: Look): Record<string, string> {
  const P = c.primary;
  const A = c.accent;
  const S = c.secondary ?? mix(P, A, 0.35);
  const W = "#ffffff";
  const K = "#000000";
  let v: Record<string, string>;
  if (look === "light") {
    const surface = W;
    const raised = mix(S, W, 0.88);
    const text = readable(mix(P, K, 0.7), W, 12);
    const head = mix(S, W, 0.78);
    v = {
      "--canvas": mix(P, W, 0.95),
      "--surface": surface,
      "--raised": raised,
      "--hover": mix(S, W, 0.78),
      "--text": text,
      "--muted": readable(mix(text, W, 0.45), W, 4.5),
      "--gold": readable(A, W, 4.5),
      "--gold-bright": readable(A, raised, 4.5),
      "--gold-deep": mix(A, W, 0.35),
      "--edge": mix(P, W, 0.75),
      "--line": alpha(P, 0.1),
      "--line-strong": alpha(P, 0.18),
      "--tint": alpha(A, 0.12),
      "--head": head,
      "--head-text": readable(S, head, 4.5),
      "--danger-text": "#b3261e",
      "--brand": P,
      "--brand-text": onColour(P),
      "color-scheme": "light",
    };
  } else if (look === "colored") {
    // Surfaces a little lighter than the main colour (or darker, if it's light).
    const toward = lum(P) < 0.35 ? W : K;
    const surface = mix(P, toward, 0.1);
    const raised = mix(P, toward, 0.18);
    const text = onColour(P);
    v = {
      "--canvas": P,
      "--surface": surface,
      "--raised": raised,
      "--hover": mix(P, toward, 0.26),
      "--text": text,
      "--muted": readable(mix(text, P, 0.35), surface, 4.5),
      "--gold": readable(A, surface, 3.5),
      "--gold-bright": readable(A, raised, 3.5),
      "--gold-deep": mix(A, surface, 0.4),
      "--edge": alpha(text, 0.22),
      "--line": alpha(text, 0.1),
      "--line-strong": alpha(text, 0.18),
      "--tint": alpha(A, 0.16),
      "--head": S,
      "--head-text": onColour(S),
      "--danger-text": text === W ? "#ffd2c8" : "#8a1c12",
      "--brand": mix(P, K, 0.3),
      "--brand-text": onColour(mix(P, K, 0.3)),
      "color-scheme": text === W ? "dark" : "light",
    };
  } else {
    const surface = mix(P, K, 0.68);
    const raised = mix(P, K, 0.55);
    const text = "#f3f1ea";
    const head = mix(S, K, 0.55);
    v = {
      "--canvas": mix(P, K, 0.82),
      "--surface": surface,
      "--raised": raised,
      "--hover": mix(P, K, 0.45),
      "--text": text,
      "--muted": readable(mix(text, surface, 0.42), surface, 4.5),
      "--gold": readable(A, surface, 4.5),
      "--gold-bright": readable(mix(A, W, 0.2), raised, 4.5),
      "--gold-deep": mix(A, surface, 0.45),
      "--edge": mix(A, surface, 0.6),
      "--line": "rgba(255,255,255,.08)",
      "--line-strong": "rgba(255,255,255,.14)",
      "--tint": alpha(A, 0.1),
      "--head": head,
      "--head-text": readable(mix(A, W, 0.2), head, 4.5),
      "--danger-text": "#ff9d86",
      "--brand": mix(P, K, 0.5),
      "--brand-text": onColour(mix(P, K, 0.5)),
      "color-scheme": "dark",
    };
  }
  return { ...v, "--accent": A, "--accent-text": onColour(A), "--secondary": S, "--secondary-text": onColour(S) };
}

/** Only the variables (for a preview's inline style). */
export function previewVars(c: Colours, look: Look): Record<string, string> {
  const { "color-scheme": _scheme, ...vars } = themeVars(c, look);
  return vars;
}

/** Inside an academy, its look applies to the whole page; leaving puts the app's own back. */
export function useAcademyTheme(a: { colors: Colours; theme?: Look; font?: string } | null | undefined) {
  const key = a ? JSON.stringify([a.colors, a.theme, a.font]) : "";
  useEffect(() => {
    if (!a) return;
    const root = document.documentElement;
    const vars = themeVars(a.colors, a.theme ?? "dark");
    for (const [k, val] of Object.entries(vars)) root.style.setProperty(k, val);
    root.style.setProperty("font-family", fontStack(a.font));
    root.dataset.look = a.theme ?? "dark";
    return () => {
      for (const k of Object.keys(vars)) root.style.removeProperty(k);
      root.style.removeProperty("font-family");
      delete root.dataset.look;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
}
