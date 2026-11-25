// The fonts an academy can choose (Settings → Font). They are Google fonts,
// bundled with the app (Fontsource) instead of loaded from Google: they work
// offline (Windows app) and visitors' browsers never contact Google. A font's
// files only download when it's actually used on screen.
//
// Most cover Arabic and English. The English-only ones get an Arabic partner
// for Arabic text.
import "@fontsource/cairo/400.css";
import "@fontsource/cairo/700.css";
import "@fontsource/tajawal/400.css";
import "@fontsource/tajawal/700.css";
import "@fontsource/almarai/400.css";
import "@fontsource/almarai/700.css";
import "@fontsource/ibm-plex-sans-arabic/400.css";
import "@fontsource/ibm-plex-sans-arabic/600.css";
import "@fontsource/readex-pro/400.css";
import "@fontsource/readex-pro/600.css";
import "@fontsource/noto-kufi-arabic/400.css";
import "@fontsource/noto-kufi-arabic/700.css";
import "@fontsource/noto-sans-arabic/400.css";
import "@fontsource/noto-sans-arabic/600.css";
import "@fontsource/poppins/400.css";
import "@fontsource/poppins/600.css";
import "@fontsource/montserrat/400.css";
import "@fontsource/montserrat/600.css";
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";

/** The app's own font (Windows' Segoe UI, Arabic from the system). */
export const SYSTEM_STACK = `"Segoe UI", system-ui, -apple-system, "Noto Sans Arabic", Tahoma, sans-serif`;

export type FontChoice = { id: string; name: string; stack: string; arabic: boolean };

export const FONTS: FontChoice[] = [
  { id: "", name: "UniApps (Segoe UI)", stack: SYSTEM_STACK, arabic: true },
  { id: "cairo", name: "Cairo", stack: `"Cairo", ${SYSTEM_STACK}`, arabic: true },
  { id: "tajawal", name: "Tajawal", stack: `"Tajawal", ${SYSTEM_STACK}`, arabic: true },
  { id: "almarai", name: "Almarai", stack: `"Almarai", ${SYSTEM_STACK}`, arabic: true },
  { id: "ibm-plex", name: "IBM Plex Sans Arabic", stack: `"IBM Plex Sans Arabic", ${SYSTEM_STACK}`, arabic: true },
  { id: "readex", name: "Readex Pro", stack: `"Readex Pro", ${SYSTEM_STACK}`, arabic: true },
  { id: "noto-kufi", name: "Noto Kufi Arabic", stack: `"Noto Kufi Arabic", ${SYSTEM_STACK}`, arabic: true },
  { id: "poppins", name: "Poppins", stack: `"Poppins", "Tajawal", ${SYSTEM_STACK}`, arabic: false },
  { id: "montserrat", name: "Montserrat", stack: `"Montserrat", "Cairo", ${SYSTEM_STACK}`, arabic: false },
  { id: "inter", name: "Inter", stack: `"Inter", "IBM Plex Sans Arabic", ${SYSTEM_STACK}`, arabic: false },
];

export function fontStack(id: string | undefined): string {
  return (FONTS.find((f) => f.id === (id ?? "")) ?? FONTS[0]).stack;
}
