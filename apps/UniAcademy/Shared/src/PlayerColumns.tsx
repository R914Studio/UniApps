// The players table's columns: what each shows, how wide it needs to be, and
// the Settings card where the owner and admins pick them and their order.
import { useMutation, useQuery } from "convex/react";
import type { MouseEvent as ReactMouseEvent, ReactNode } from "react";
import { api } from "../../Backend/convex/_generated/api";
import { DEFAULT_PLAYER_COLUMNS, PLAYER_COLUMNS, isPlayerColumn, type PlayerColumn } from "../../Backend/convex/columns";
import { useI18n, type Key } from "./i18n";
import { sportForm, type SportForm } from "./sports";
import { showPhone, telTarget } from "../../Backend/convex/phones";
import { Button, Card, useAction, waLink } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;
export type PlayerRow = NonNullable<ReturnType<typeof useQuery<typeof api.players.list>>>[number];
type T = ReturnType<typeof useI18n>["t"];

/** The room the name column needs; the others are fitted after it. */
export const NAME_WIDTH = 210;

type Ctx = { t: T; lang: "en" | "ar"; form: SportForm; country: string | undefined; teams: Map<string, { name: string; color: string }> };

type ColumnDef = {
  /** About how wide it needs to be, in pixels. */
  width: number;
  label: (c: Ctx) => string;
  cell: (p: PlayerRow, c: Ctx) => ReactNode;
  /** Whether it applies to the academy's sport. */
  applies?: (form: SportForm) => boolean;
  ltr?: boolean;
};

/** A link in a row: opens itself, not the player. */
const stop = (e: ReactMouseEvent) => e.stopPropagation();
const dash = (x: ReactNode) => (x === undefined || x === null || x === "" ? <span className="muted">—</span> : x);
/** Free text on one line, cut with "…"; the whole text shows on hover. */
const longText = (s: string) => dash(s && <span className="ellipsis cell-notes" dir="auto" title={s}>{s}</span>);
const phoneLink = (s: string, country: string | undefined) => dash(s && <bdi dir="ltr"><a onClick={stop} href={`tel:${telTarget(s, country)}`}>{showPhone(s, country)}</a></bdi>);
const emailLink = (s: string) => dash(s && <bdi dir="ltr" className="ellipsis"><a onClick={stop} href={`mailto:${s}`}>{s}</a></bdi>);

export const COLUMNS: Record<PlayerColumn, ColumnDef> = {
  regNumber: { width: 110, label: ({ t }) => t("colRegNumber"), cell: (p) => <bdi dir="ltr">{p.regNumber}</bdi>, ltr: true },
  otherName: { width: 160, label: ({ t }) => t("otherName"), cell: (p) => <span dir="auto">{dash(p.otherName)}</span> },
  middleName: { width: 130, label: ({ t }) => t("middleName"), cell: (p) => <span dir="auto">{dash(p.middleName)}</span> },
  age: { width: 64, label: ({ t }) => t("colAge"), cell: (p) => p.age },
  birthDate: { width: 116, label: ({ t }) => t("birthDate"), cell: (p) => <bdi dir="ltr">{p.birthDate}</bdi> },
  gender: { width: 80, label: ({ t }) => t("gender"), cell: (p, { t }) => t(p.gender) },
  teams: {
    width: 140,
    label: ({ t }) => t("teams"),
    cell: (p, { teams }) =>
      p.teamIds.length === 0 ? (
        dash("")
      ) : (
        <span className="cell-teams">
          {p.teamIds.map((id) => {
            const tm = teams.get(id);
            return tm ? (
              <span key={id} className="cell-team">
                <span className="dot" style={{ background: tm.color }} />
                {tm.name}
              </span>
            ) : null;
          })}
        </span>
      ),
  },
  position: { width: 120, label: ({ t }) => t("position"), cell: (p) => dash(p.position) },
  jersey: { width: 64, label: ({ t }) => t("colJersey"), cell: (p) => (p.jersey === undefined ? dash("") : <span className="jersey small">{p.jersey}</span>), applies: (f) => f.jersey },
  side: {
    width: 90,
    label: ({ t, form }) => (form.side === "hand" ? t("preferredHand") : t("preferredFoot")),
    cell: (p, { t }) => dash(p.side && t(p.side)),
    applies: (f) => f.side !== null,
  },
  level: { width: 110, label: ({ t }) => t("level"), cell: (p, { t }) => dash(p.level && t(`level_${p.level}` as Key)) },
  extra: { width: 120, label: ({ form, lang }) => form.extra?.label[lang] ?? "", cell: (p) => dash(p.extra), applies: (f) => f.extra !== null },
  heightCm: { width: 90, label: ({ t }) => t("heightCm"), cell: (p) => dash(p.heightCm) },
  weightKg: { width: 90, label: ({ t }) => t("weightKg"), cell: (p) => dash(p.weightKg) },
  nationality: { width: 110, label: ({ t }) => t("nationality"), cell: (p) => <span dir="auto">{dash(p.nationality)}</span> },
  idNumber: { width: 140, label: ({ t }) => t("idNumber"), cell: (p) => dash(p.idNumber && <bdi dir="ltr">{p.idNumber}</bdi>) },
  phone: { width: 140, label: ({ t }) => t("playerPhone"), cell: (p, { country }) => phoneLink(p.phone, country) },
  email: { width: 200, label: ({ t }) => t("playerEmail"), cell: (p) => emailLink(p.email) },
  guardian: {
    width: 150,
    label: ({ t }) => t("colGuardian"),
    // The name only: the phone and email have their own columns.
    cell: (p) => dash(p.guardian?.name && <span dir="auto">{p.guardian.name}</span>),
  },
  guardianRelation: { width: 120, label: ({ t }) => t("colGuardianRelation"), cell: (p) => <span dir="auto">{dash(p.guardianRelation)}</span> },
  guardianPhone: { width: 140, label: ({ t }) => t("colGuardianPhone"), cell: (p, { country }) => phoneLink(p.guardianPhone, country) },
  guardianWhatsapp: {
    width: 140,
    label: ({ t }) => t("colGuardianWhatsapp"),
    cell: (p, { country }) => dash(p.guardianWhatsapp && <bdi dir="ltr"><a onClick={stop} href={waLink(p.guardianWhatsapp, country)} target="_blank" rel="noreferrer">{showPhone(p.guardianWhatsapp, country)}</a></bdi>),
  },
  guardianEmail: { width: 200, label: ({ t }) => t("colGuardianEmail"), cell: (p) => emailLink(p.guardianEmail) },
  // Medical: empty for roles that may not see medical details.
  bloodType: { width: 90, label: ({ t }) => t("bloodType"), cell: (p) => dash(p.bloodType && <bdi dir="ltr">{p.bloodType}</bdi>) },
  allergies: { width: 180, label: ({ t }) => t("allergies"), cell: (p) => longText(p.allergies) },
  conditions: { width: 180, label: ({ t }) => t("conditions"), cell: (p) => longText(p.conditions) },
  medication: { width: 180, label: ({ t }) => t("medication"), cell: (p) => longText(p.medication) },
  emergencyName: { width: 150, label: ({ t }) => t("emergencyName"), cell: (p) => <span dir="auto">{dash(p.emergencyName)}</span> },
  emergencyPhone: { width: 140, label: ({ t }) => t("emergencyPhone"), cell: (p, { country }) => phoneLink(p.emergencyPhone, country) },
  joinDate: { width: 116, label: ({ t }) => t("joinDate"), cell: (p) => <bdi dir="ltr">{p.joinDate}</bdi> },
  // One line, cut with "…"; the whole note shows on hover and in the profile.
  notes: {
    width: 220,
    label: ({ t }) => t("notes"),
    cell: (p) => longText(p.notes),
  },
};

export type SortKey = "name" | PlayerColumn;
export type SortState = { key: SortKey; desc: boolean };

/** What a column sorts by (empty values always go last). */
function sortValue(p: PlayerRow, key: SortKey, c: Ctx): string | number | undefined {
  switch (key) {
    case "name":
      return `${p.firstName} ${p.lastName}`;
    case "age":
      return p.age;
    case "gender":
      return c.t(p.gender);
    case "teams":
      return p.teamIds.map((id) => c.teams.get(id)?.name ?? "").filter(Boolean).sort().join(", ") || undefined;
    case "side":
      return p.side ? c.t(p.side) : undefined;
    case "level":
      return p.level ? ["beginner", "intermediate", "advanced", "elite"].indexOf(p.level) : undefined;
    case "guardian":
      return p.guardian?.name || undefined;
    default: {
      const v = (p as Record<string, unknown>)[key];
      return v === "" || v === null ? undefined : (v as string | number | undefined);
    }
  }
}

/** Whether a player has something in a column (cards skip the empty ones). */
export function hasValue(p: PlayerRow, key: PlayerColumn, c: Ctx): boolean {
  return sortValue(p, key, c) !== undefined;
}

/** The players in the order of the clicked header. */
export function sortPlayers(list: PlayerRow[], sort: SortState, c: Ctx): PlayerRow[] {
  const key = sort.key === "name" || isPlayerColumn(sort.key) ? sort.key : "name";
  const coll = new Intl.Collator(c.lang, { numeric: true, sensitivity: "base" });
  return [...list].sort((a, b) => {
    const [x, y] = [sortValue(a, key, c), sortValue(b, key, c)];
    if (x === undefined || y === undefined) return x === y ? 0 : x === undefined ? 1 : -1;
    const d = typeof x === "number" && typeof y === "number" ? x - y : coll.compare(String(x), String(y));
    return (sort.desc ? -d : d) || coll.compare(`${a.firstName} ${a.lastName}`, `${b.firstName} ${b.lastName}`);
  });
}

/** The academy's chosen columns that apply to its sport, in order. */
export function chosenColumns(academy: Academy): PlayerColumn[] {
  const form = sportForm(academy.sport);
  const list = (academy.playerColumns ?? DEFAULT_PLAYER_COLUMNS).filter(isPlayerColumn);
  return list.filter((c) => COLUMNS[c].applies?.(form) ?? true);
}

/** As many of the columns as fit in `width`, from the start of the list. */
export function fitColumns(cols: PlayerColumn[], width: number): PlayerColumn[] {
  let room = width - NAME_WIDTH;
  const out: PlayerColumn[] = [];
  for (const c of cols) {
    room -= COLUMNS[c].width;
    if (room < 0) break;
    out.push(c);
  }
  return out;
}

/** Settings → Players table: which columns, in which order. */
export function PlayerColumnsSection({ academy }: { academy: Academy }) {
  const { t, lang } = useI18n();
  const save = useMutation(api.academies.setPlayerColumns);
  const { busy, error, run } = useAction();
  const form = sportForm(academy.sport);
  const ctx: Ctx = { t, lang, form, country: academy.country, teams: new Map() };
  const usable = PLAYER_COLUMNS.filter((c) => COLUMNS[c].applies?.(form) ?? true);
  const cols = chosenColumns(academy);
  const set = (next: PlayerColumn[]) => run(() => save({ academyId: academy._id, columns: next }));
  const label = (c: PlayerColumn) => COLUMNS[c].label(ctx);
  const unused = usable.filter((c) => !cols.includes(c));

  return (
    <Card
      title={t("playerColumns")}
      className="anchor-player-columns"
      actions={
        academy.playerColumns && (
          <Button kind="ghost" disabled={busy} onClick={() => run(() => save({ academyId: academy._id, columns: null }))}>
            {t("resetDefault")}
          </Button>
        )
      }
    >
      <p className="muted small">{t("playerColumnsHint")}</p>
      <div className="stack-tight column-list">
        <div className="list-row column-row fixed">
          <span className="column-num">1</span>
          <span className="list-main">{t("colName")}</span>
          <span className="muted small">{t("alwaysFirst")}</span>
        </div>
        {cols.map((c, i) => (
          <div key={c} className="list-row column-row">
            <span className="column-num">{i + 2}</span>
            <select
              className="grow"
              value={c}
              aria-label={t("column")}
              disabled={busy}
              onChange={(e) => {
                const next = [...cols];
                next[i] = e.target.value as PlayerColumn;
                set(next);
              }}
            >
              {[c, ...unused].map((x) => (
                <option key={x} value={x}>
                  {label(x)}
                </option>
              ))}
            </select>
            <div className="list-side">
              <button type="button" className="eval-remove" disabled={busy || i === 0} aria-label={t("moveUp")} onClick={() => set(swap(cols, i, i - 1))}>
                ↑
              </button>
              <button type="button" className="eval-remove" disabled={busy || i === cols.length - 1} aria-label={t("moveDown")} onClick={() => set(swap(cols, i, i + 1))}>
                ↓
              </button>
              <button type="button" className="eval-remove" disabled={busy} aria-label={t("remove")} onClick={() => set(cols.filter((x) => x !== c))}>
                ✕
              </button>
            </div>
          </div>
        ))}
      </div>
      {unused.length > 0 && (
        <div className="row add-row">
          <select
            className="grow"
            value=""
            disabled={busy}
            aria-label={t("addColumn")}
            onChange={(e) => e.target.value && set([...cols, e.target.value as PlayerColumn])}
          >
            <option value="">+ {t("addColumn")}</option>
            {unused.map((x) => (
              <option key={x} value={x}>
                {label(x)}
              </option>
            ))}
          </select>
        </div>
      )}
      {error && <div className="error">{error}</div>}
    </Card>
  );
}

function swap<X>(list: X[], i: number, j: number): X[] {
  const next = [...list];
  [next[i], next[j]] = [next[j], next[i]];
  return next;
}
