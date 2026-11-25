// Small building blocks in the UniApps design language.
import { ConvexError } from "convex/values";
import { useEffect, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { useI18n } from "./i18n";

export function Button({ kind = "plain", ...props }: ButtonHTMLAttributes<HTMLButtonElement> & { kind?: "primary" | "plain" | "danger" | "ghost" }) {
  return <button {...props} className={`btn btn-${kind} ${props.className ?? ""}`} />;
}

export function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && <span className="field-hint">{hint}</span>}
    </label>
  );
}

export function Card({ title, actions, children, className }: { title?: string; actions?: ReactNode; children: ReactNode; className?: string }) {
  return (
    <section className={`card ${className ?? ""}`}>
      {(title || actions) && (
        <header className="card-head">
          {title && <h2>{title}</h2>}
          {actions && <div className="card-actions">{actions}</div>}
        </header>
      )}
      {children}
    </section>
  );
}

export function Modal({ title, onClose, children }: { title: string; onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="modal-backdrop" onMouseDown={onClose}>
      <div className="modal" role="dialog" aria-label={title} onMouseDown={(e) => e.stopPropagation()}>
        <h2>{title}</h2>
        {children}
      </div>
    </div>
  );
}

/** The UniAcademy mark: a gold shield with a U, on the family's dark green. */
export function Mark({ size = 40 }: { size?: number }) {
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
      <defs>
        <linearGradient id="ua-gold" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#F6D365" />
          <stop offset="1" stopColor="#C9961E" />
        </linearGradient>
      </defs>
      <rect x="2" y="2" width="60" height="60" rx="15" fill="#0F3D2E" />
      <path d="M32 9 L51 16 V31 C51 43 43 51 32 55 C21 51 13 43 13 31 V16 Z" fill="url(#ua-gold)" />
      <path d="M24 22 V33 A8 8 0 0 0 40 33 V22" fill="none" stroke="#0F3D2E" strokeWidth="5" strokeLinecap="round" />
    </svg>
  );
}

/** The message for an error from the backend or a sign-in result. */
export function useErrorText() {
  const { maybe, t } = useI18n();
  return (e: unknown): string => {
    if (e instanceof ConvexError) {
      const data = e.data as { code?: string; message?: string };
      return maybe(`err_${data.code}`, data.message ?? t("err_OTHER"));
    }
    if (typeof e === "object" && e && "error" in e) return maybe(`err_${(e as { error: string }).error}`, t("err_OTHER"));
    return t("err_OTHER");
  };
}

/** Runs `fn`, keeping track of busy and error state for a form. */
export function useAction() {
  const errorText = useErrorText();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const run = async (fn: () => Promise<unknown>) => {
    setBusy(true);
    setError("");
    try {
      await fn();
      return true;
    } catch (e) {
      setError(errorText(e));
      return false;
    } finally {
      setBusy(false);
    }
  };
  return { busy, error, setError, run };
}

/** Black or white, whichever reads better on `hex`. */
export function textOn(hex: string): string {
  const n = parseInt(hex.slice(1), 16);
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((c) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum > 0.4 ? "#10130F" : "#F3EBD3";
}
