// Small building blocks in the UniApps design language.
import { ConvexError } from "convex/values";
import { useEffect, useRef, useState, type ButtonHTMLAttributes, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { COUNTRY_CODES, isCountry, phonePattern, toE164, waDigits } from "../../Backend/convex/phones";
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

/** A question before something is removed or changed for good: Cancel or the action. */
export function ConfirmDialog({
  title,
  message,
  action,
  danger,
  busy,
  onConfirm,
  onClose,
}: {
  title: string;
  message: ReactNode;
  /** The confirm button's label. */
  action: string;
  danger?: boolean;
  busy?: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const { t } = useI18n();
  return (
    <Modal title={title} onClose={onClose}>
      <p className="confirm-message">{message}</p>
      <div className="row end">
        <Button type="button" onClick={onClose}>
          {t("cancel")}
        </Button>
        <Button type="button" kind={danger ? "danger" : "primary"} onClick={onConfirm} disabled={busy} autoFocus>
          {busy ? t("working") : action}
        </Button>
      </div>
    </Modal>
  );
}

export type MenuItem = { label: string; icon?: string; onSelect: () => void };

/**
 * A ⋮ button that opens a small list of actions. The list floats above the
 * page (so a table or card doesn't cut it off), opens upwards near the bottom
 * of the screen, and closes on a pick, a click elsewhere, Escape or scrolling.
 * Clicks inside never reach what the button sits in (a row that opens a player).
 */
export function ActionMenu({ items, label }: { items: MenuItem[]; label: string }) {
  const [at, setAt] = useState<DOMRect | null>(null);
  const button = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!at) return;
    const outside = (e: Event) => {
      const n = e.target as Node;
      if (!menu.current?.contains(n) && !button.current?.contains(n)) setAt(null);
    };
    const close = () => setAt(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setAt(null);
      button.current?.focus();
    };
    document.addEventListener("mousedown", outside);
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", outside);
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
      document.removeEventListener("keydown", onKey);
    };
  }, [at]);
  useEffect(() => {
    if (at) menu.current?.querySelector("button")?.focus();
  }, [at]);
  if (items.length === 0) return null;

  // Lined up with the button's far edge (right in English, left in Arabic).
  const rtl = document.documentElement.dir === "rtl";
  const style: React.CSSProperties = {};
  if (at) {
    if (rtl) style.left = at.left;
    else style.right = window.innerWidth - at.right;
    if (at.bottom + 8 + items.length * 44 > window.innerHeight) style.bottom = window.innerHeight - at.top + 4;
    else style.top = at.bottom + 4;
  }
  // Up and down move between the actions.
  const onMenuKey = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    const all = [...(menu.current?.querySelectorAll("button") ?? [])];
    const i = all.indexOf(document.activeElement as HTMLButtonElement);
    all[(i + (e.key === "ArrowDown" ? 1 : all.length - 1)) % all.length]?.focus();
  };
  return (
    <span className="action-menu" onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.stopPropagation()}>
      <button
        ref={button}
        type="button"
        className={`action-menu-button ${at ? "on" : ""}`}
        aria-label={label}
        title={label}
        aria-haspopup="menu"
        aria-expanded={!!at}
        onClick={() => setAt(at ? null : button.current!.getBoundingClientRect())}
      >
        ⋮
      </button>
      {at &&
        createPortal(
          <div ref={menu} className="action-menu-list" role="menu" style={style} onClick={(e) => e.stopPropagation()} onKeyDown={onMenuKey}>
            {items.map((it) => (
              <button
                key={it.label}
                type="button"
                role="menuitem"
                onClick={() => {
                  setAt(null);
                  it.onSelect();
                }}
              >
                <span className="action-menu-icon" aria-hidden>
                  {it.icon}
                </span>
                {it.label}
              </button>
            ))}
          </div>,
          document.body,
        )}
    </span>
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

/**
 * Enter in a suggestion field (an input with a datalist) never submits the
 * form: when the list is open it picks the highlighted suggestion; when the
 * field doesn't hold one of the suggestions yet, it opens the list. Put
 * `onKeyDown` on the <form> and call `skip()` at the top of onSubmit (after
 * preventDefault): it returns true when this submit came from such an Enter.
 */
export function useNoEnterSubmitFromLists() {
  const flag = useRef(false);
  return {
    onKeyDown: (e: React.KeyboardEvent<HTMLFormElement>) => {
      const el = e.target;
      if (e.key !== "Enter" || !(el instanceof HTMLInputElement) || !el.list) return;
      flag.current = true;
      setTimeout(() => {
        flag.current = false;
        // After the browser has applied a picked suggestion: if the value is
        // still not one of them, the list wasn't open, so open it.
        const options = [...(el.list?.options ?? [])].map((o) => o.value);
        if (!options.includes(el.value)) {
          try {
            el.showPicker();
          } catch {
            // Browser can't open a datalist from code; ArrowDown still works.
          }
        }
      }, 0);
    },
    skip: () => {
      const was = flag.current;
      flag.current = false;
      return was;
    },
  };
}

/** A country's name in the app's language; an older country typed as text, as it is. */
export function countryName(code: string | undefined, lang: "en" | "ar"): string | undefined {
  if (!isCountry(code)) return code;
  return new Intl.DisplayNames([lang], { type: "region" }).of(code) ?? code;
}

/** The country of this browser's language settings (ar-SA → SA), if it's one. */
export function browserCountry(): string {
  for (const l of navigator.languages ?? [navigator.language]) {
    const region = l.split("-")[1]?.toUpperCase();
    if (isCountry(region)) return region;
  }
  return "";
}

/** Every country, by name in the app's language. */
export function CountrySelect({ value, onChange, required }: { value: string; onChange: (code: string) => void; required?: boolean }) {
  const { lang } = useI18n();
  const list = COUNTRY_CODES.map((code) => ({ code, name: countryName(code, lang) ?? code })).sort((a, b) => a.name.localeCompare(b.name, lang));
  return (
    <select value={value} onChange={(e) => onChange(e.target.value)} required={required}>
      <option value="">—</option>
      {/* An older country typed as text stays until one is picked. */}
      {value && !isCountry(value) && <option value={value}>{value}</option>}
      {list.map((c) => (
        <option key={c.code} value={c.code}>
          {c.name}
        </option>
      ))}
    </select>
  );
}

/** A WhatsApp chat link: the country code comes from the academy's country. */
export function waLink(phone: string, country: string | undefined) {
  return `https://wa.me/${waDigits(phone, country)}`;
}

/**
 * A phone number field, checked against the academy's country: a wrong
 * number stops the form from being sent and says how to write it.
 */
export function PhoneInput({
  value,
  onChange,
  country,
}: {
  value: string;
  onChange: (value: string) => void;
  country: string | undefined;
}) {
  const { t } = useI18n();
  const ref = useRef<HTMLInputElement>(null);
  const example = phonePattern(country);
  const { problem } = toE164(value, country);
  const message = !problem ? "" : problem === "needsCountry" ? t("phoneNeedsCountry") : t("phoneFormat", { example: example ?? "" });
  useEffect(() => ref.current?.setCustomValidity(message), [message]);
  return (
    <input
      ref={ref}
      type="tel"
      dir="ltr"
      value={value}
      placeholder={example}
      onChange={(e) => onChange(e.target.value)}
      maxLength={40}
    />
  );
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
