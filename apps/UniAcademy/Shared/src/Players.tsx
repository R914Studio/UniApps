// The Players section: the list (search, filters), registering and editing a
// player (with photo and the "is this the same person?" check), and a
// player's profile (docs/specification.md §5).
import { useMutation, useQuery } from "convex/react";
import {
  useDeferredValue,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Id } from "../../Backend/convex/_generated/dataModel";
import { useI18n, type Key } from "./i18n";
import { Evaluations, QuickEvaluation } from "./Evaluations";
import { PhotoPicker, type CroppedPhoto } from "./PhotoPicker";
import { COLUMNS, chosenColumns, fitColumns, hasValue, sortPlayers, type SortKey, type SortState } from "./PlayerColumns";
import { sportForm } from "./sports";
import { PlayerTeams, PlayerTeamsDialog } from "./Teams";
import { showPhone, telTarget } from "../../Backend/convex/phones";
import { ActionMenu, Button, Card, Field, PhoneInput, useAction, useNoEnterSubmitFromLists, waLink, type MenuItem } from "./ui";

type Academy = NonNullable<
  ReturnType<typeof useQuery<typeof api.academies.get>>
>;
type Profile = NonNullable<ReturnType<typeof useQuery<typeof api.players.get>>>;
const REGISTERS = ["owner", "admin", "registrar"];
/** Who may add evaluations (Backend CAN.evaluate). */
const EVALUATORS = ["owner", "admin", "coach"];
type ListPlayer = NonNullable<ReturnType<typeof useQuery<typeof api.players.list>>>[number];

// ---------------------------------------------------------------- list

export function PlayersList({ academy }: { academy: Academy }) {
  const { t } = useI18n();
  const [archived, setArchived] = useState(false);
  const [gender, setGender] = useState<"" | "male" | "female">("");
  const [search, setSearch] = useState("");
  const [teamId, setTeamId] = useState("");
  const [born, setBorn] = useState("");
  // Table or cards, and the table's sort: remembered on this device.
  const [view, setView] = useState<"table" | "cards">(() => (localStorage.getItem("ua.playersView") === "cards" ? "cards" : "table"));
  const [sort, setSort] = useState<SortState>(() => {
    try {
      return JSON.parse(localStorage.getItem("ua.playersSort") ?? "") as SortState;
    } catch {
      return { key: "name", desc: false };
    }
  });
  useEffect(() => localStorage.setItem("ua.playersView", view), [view]);
  useEffect(() => localStorage.setItem("ua.playersSort", JSON.stringify(sort)), [sort]);
  const players = useQuery(api.players.list, {
    academyId: academy._id,
    archived,
  });
  const teams = useQuery(api.teams.list, { academyId: academy._id }) ?? [];
  // The birth years among the players, newest first (for the filter).
  const years = useMemo(() => [...new Set((players ?? []).map((p) => p.birthDate.slice(0, 4)))].sort().reverse(), [players]);
  const q = useDeferredValue(search);
  const shown = useMemo(() => {
    const needle = fold(q);
    // Phone numbers: "055 123…" should find "+966 55 123…", so leading zeros don't count.
    const digits = q.replace(/\D/g, "").replace(/^0+/, "");
    return (players ?? []).filter((p) => {
      if (gender && p.gender !== gender) return false;
      if (teamId && !p.teamIds.includes(teamId as Id<"teams">)) return false;
      if (born && !p.birthDate.startsWith(born)) return false;
      if (!needle) return true;
      const hay = fold(
        `${p.firstName} ${p.lastName} ${p.otherName} ${p.regNumber} ${p.position}`,
      );
      return (
        hay.includes(needle) ||
        (digits.length >= 3 && p.phones.replace(/\D/g, "").includes(digits))
      );
    });
  }, [players, q, gender, teamId, born]);
  const canRegister = REGISTERS.includes(academy.role);
  const navigate = useNavigate();
  const { lang } = useI18n();

  // The table shows as many of the academy's columns as fit, in its order.
  const wrap = useRef<HTMLDivElement>(null);
  const head = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState(1000);
  const [headHeight, setHeadHeight] = useState(0);
  useLayoutEffect(() => {
    const ro = new ResizeObserver(() => {
      if (wrap.current) setWidth(wrap.current.clientWidth);
      if (head.current) setHeadHeight(head.current.offsetHeight);
    });
    if (wrap.current) ro.observe(wrap.current);
    if (head.current) ro.observe(head.current);
    return () => ro.disconnect();
  }, []);
  const chosen = chosenColumns(academy);
  const cols = fitColumns(chosen, width);
  const ctx = useMemo(
    () => ({
      t,
      lang,
      form: sportForm(academy.sport),
      country: academy.country,
      teams: new Map(
        teams.map((tm) => [
          tm._id as string,
          { name: tm.name, color: tm.color },
        ]),
      ),
    }),
    [t, lang, academy.sport, academy.country, teams],
  );
  const sorted = useMemo(() => sortPlayers(shown, sort, ctx), [shown, sort, ctx]);
  const open = (id: string) => navigate(`/a/${academy._id}/players/${id}`);

  // ⋮ beside each player: quick actions, each in a pop-up or its own page.
  const [action, setAction] = useState<{ kind: "teams" | "evaluate"; player: ListPlayer } | null>(null);
  const canEvaluate = EVALUATORS.includes(academy.role);
  const menuFor = (p: ListPlayer): MenuItem[] =>
    ([] as (MenuItem | false)[]).concat(
      canRegister && !archived && { label: t("addToTeam"), icon: "⊕", onSelect: () => setAction({ kind: "teams", player: p }) },
      canRegister && { label: t("edit"), icon: "✎", onSelect: () => navigate(`/a/${academy._id}/players/${p._id}/edit`, { state: { from: "list" } }) },
      canEvaluate && !archived && { label: t("evaluate"), icon: "★", onSelect: () => setAction({ kind: "evaluate", player: p }) },
    ).filter((x): x is MenuItem => !!x);
  const hasMenu = canRegister || canEvaluate;

  return (
    <div
      className="stack players-page"
      ref={wrap}
      style={{ "--head-h": `${headHeight}px` } as React.CSSProperties}
    >
      {/* Search and filters stay at the top while the list scrolls. */}
      <div className="players-head" ref={head}>
        <div className="players-bar">
          <input
            type="search"
            className="grow"
            placeholder={t("searchPlayers")}
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
          {canRegister && (
            <Link
              to={`/a/${academy._id}/players/new`}
              className="btn btn-primary"
              title={t("registerPlayer")}
              aria-label={t("registerPlayer")}
            >
              +<span className="wide-only"> {t("registerPlayer")}</span>
            </Link>
          )}
        </div>
        <div className="row wrap players-filters">
          <Chip on={!archived} onClick={() => setArchived(false)}>
            {t("active")}
          </Chip>
          <Chip on={archived} onClick={() => setArchived(true)}>
            {t("archived")}
          </Chip>
          <span className="chip-gap" />
          <Chip on={gender === ""} onClick={() => setGender("")}>
            {t("all")}
          </Chip>
          <Chip on={gender === "male"} onClick={() => setGender("male")}>
            {t("boys")}
          </Chip>
          <Chip on={gender === "female"} onClick={() => setGender("female")}>
            {t("girls")}
          </Chip>
          {teams.length > 0 && (
            <select
              className="filter-select"
              value={teamId}
              onChange={(e) => setTeamId(e.target.value)}
              aria-label={t("teams")}
            >
              <option value="">{t("allTeams")}</option>
              {teams.map((tm) => (
                <option key={tm._id} value={tm._id}>
                  {tm.name}
                </option>
              ))}
            </select>
          )}
          {years.length > 1 && (
            <select className="filter-select" value={born} onChange={(e) => setBorn(e.target.value)} aria-label={t("bornIn")}>
              <option value="">{t("allYears")}</option>
              {years.map((y) => (
                <option key={y} value={y}>
                  {t("bornInYear", { year: y })}
                </option>
              ))}
            </select>
          )}
          <span className="grow" />
          <div className="view-switch" role="group" aria-label={t("view")}>
            <button type="button" className={view === "table" ? "on" : ""} aria-pressed={view === "table"} onClick={() => setView("table")} title={t("viewTable")}>
              ☰ <span className="wide-only">{t("viewTable")}</span>
            </button>
            <button type="button" className={view === "cards" ? "on" : ""} aria-pressed={view === "cards"} onClick={() => setView("cards")} title={t("viewCards")}>
              ▦ <span className="wide-only">{t("viewCards")}</span>
            </button>
          </div>
          {players && (
            <span className="muted small">
              {t("playerCount", { n: String(shown.length) })}
            </span>
          )}
        </div>
      </div>
      {players === undefined ? (
        <div className="muted">…</div>
      ) : shown.length === 0 ? (
        <Card>
          <p className="muted">
            {academy.role === "coach"
              ? t("coachNoTeamPlayers")
              : players.length === 0
                ? archived
                  ? t("noArchived")
                  : t("noPlayers")
                : t("noMatches")}
          </p>
        </Card>
      ) : (
        view === "cards" ? (
          <div className="player-grid">
            {sorted.map((p) => (
              // Not a <Link>: the fields may hold links (phone, email).
              <div
                key={p._id}
                className="player-card"
                role="link"
                tabIndex={0}
                onClick={() => open(p._id)}
                onKeyDown={(e) => e.key === "Enter" && e.target === e.currentTarget && open(p._id)}
              >
                <Avatar url={p.thumbUrl} name={p.firstName} size={56} />
                <div className="list-main">
                  <div className="player-name">
                    <bdi>
                      {p.firstName} {p.lastName}
                    </bdi>
                  </div>
                  {/* The same fields as the table's columns, in the same order. */}
                  <div className="card-fields">
                    {chosen
                      .filter((c) => c !== "jersey" && hasValue(p, c, ctx))
                      .map((c) => (
                        <div key={c} className="card-field">
                          <span className="muted">{COLUMNS[c].label(ctx)}</span>
                          <span className="card-value">{COLUMNS[c].cell(p, ctx)}</span>
                        </div>
                      ))}
                  </div>
                </div>
                {chosen.includes("jersey") && p.jersey !== undefined && <div className="jersey">{p.jersey}</div>}
                {hasMenu && <ActionMenu items={menuFor(p)} label={t("actions")} />}
              </div>
            ))}
          </div>
        ) : (
          <table className="players-table">
            <thead>
              <tr>
                {(["name", ...cols] as SortKey[]).map((c) => {
                  const on = sort.key === c;
                  return (
                    <th key={c} className={`col-${c}`} aria-sort={on ? (sort.desc ? "descending" : "ascending") : "none"}>
                      <button type="button" className={`th-sort ${on ? "on" : ""}`} onClick={() => setSort({ key: c, desc: on ? !sort.desc : false })}>
                        {c === "name" ? t("colName") : COLUMNS[c].label(ctx)}
                        <span className="sort-mark" aria-hidden>
                          {on ? (sort.desc ? "▼" : "▲") : "↕"}
                        </span>
                      </button>
                    </th>
                  );
                })}
                {hasMenu && <th className="col-menu" aria-label={t("actions")} />}
              </tr>
            </thead>
            <tbody>
              {sorted.map((p) => (
                <tr key={p._id} onClick={() => open(p._id)}>
                  <td className="col-name">
                    <Link to={`/a/${academy._id}/players/${p._id}`} onClick={(e) => e.stopPropagation()}>
                      <Avatar url={p.thumbUrl} name={p.firstName} size={34} />
                      <bdi>
                        {p.firstName} {p.lastName}
                      </bdi>
                    </Link>
                  </td>
                  {cols.map((c) => (
                    <td key={c} className={`col-${c}`}>
                      {COLUMNS[c].cell(p, ctx)}
                    </td>
                  ))}
                  {hasMenu && (
                    <td className="col-menu">
                      <ActionMenu items={menuFor(p)} label={t("actions")} />
                    </td>
                  )}
                </tr>
              ))}
            </tbody>
          </table>
        )
      )}
      {action?.kind === "teams" && <PlayerTeamsDialog academy={academy} player={action.player} onClose={() => setAction(null)} />}
      {action?.kind === "evaluate" && <QuickEvaluation academy={academy} player={action.player} onClose={() => setAction(null)} />}
    </div>
  );
}

function Chip({
  on,
  onClick,
  children,
}: {
  on: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      className={`chip ${on ? "on" : ""}`}
      onClick={onClick}
      aria-pressed={on}
    >
      {children}
    </button>
  );
}

export function Avatar({
  url,
  name,
  size,
}: {
  url: string | null;
  name: string;
  size: number;
}) {
  return url ? (
    <img
      src={url}
      alt=""
      className="player-photo"
      style={{ width: size, height: size }}
    />
  ) : (
    <div
      className="player-photo empty"
      style={{ width: size, height: size, fontSize: size * 0.4 }}
    >
      {name.slice(0, 1).toUpperCase()}
    </div>
  );
}

/** For searching: ignore case, accents and Arabic letter variants. */
function fold(s: string): string {
  return s
    .normalize("NFKD")
    .replace(/[̀-ًͯ-ٰٟـ]/g, "")
    .replace(/[إأآٱ]/g, "ا")
    .replace(/ة/g, "ه")
    .replace(/ى/g, "ي")
    .toLowerCase()
    .trim();
}

// ---------------------------------------------------------------- form

type Guardian = {
  name: string;
  relation: string;
  phone: string;
  whatsapp: string;
  email: string;
};
type FormState = {
  firstName: string;
  middleName: string;
  lastName: string;
  otherName: string;
  birthDate: string;
  gender: "male" | "female" | "";
  nationality: string;
  idNumber: string;
  phone: string;
  email: string;
  guardians: Guardian[];
  bloodType: string;
  allergies: string;
  conditions: string;
  medication: string;
  emergencyName: string;
  emergencyPhone: string;
  regNumber: string;
  joinDate: string;
  notes: string;
  position: string;
  side: "" | "left" | "right" | "both";
  jersey: string;
  heightCm: string;
  weightKg: string;
  level: "" | "beginner" | "intermediate" | "advanced" | "elite";
  extra: string;
};

/** Today on this device (not in UTC), as YYYY-MM-DD. */
const today = () => new Date().toLocaleDateString("en-CA");
const blank = (): FormState => ({
  firstName: "",
  middleName: "",
  lastName: "",
  otherName: "",
  birthDate: "",
  gender: "",
  nationality: "",
  idNumber: "",
  phone: "",
  email: "",
  guardians: [{ name: "", relation: "", phone: "", whatsapp: "", email: "" }],
  bloodType: "",
  allergies: "",
  conditions: "",
  medication: "",
  emergencyName: "",
  emergencyPhone: "",
  regNumber: "",
  joinDate: today(),
  notes: "",
  position: "",
  side: "",
  jersey: "",
  heightCm: "",
  weightKg: "",
  level: "",
  extra: "",
});

/** The form, filled in; phone numbers as written at home in the academy's country. */
function fromProfile(p: Profile, country: string | undefined): FormState {
  const ph = (x: string | undefined) => (x ? showPhone(x, country) : "");
  const s = p.registration.sport;
  const m = p.person.medical ?? {};
  const str = (n: number | undefined) => (n === undefined ? "" : String(n));
  return {
    firstName: p.person.firstName,
    middleName: p.person.middleName ?? "",
    lastName: p.person.lastName,
    otherName: p.person.otherName ?? "",
    birthDate: p.person.birthDate,
    gender: p.person.gender,
    nationality: p.person.nationality ?? "",
    idNumber: p.person.idNumber ?? "",
    phone: ph(p.person.phone),
    email: p.person.email ?? "",
    guardians: p.person.guardians.map((g) => ({
      name: g.name,
      relation: g.relation ?? "",
      phone: ph(g.phone),
      // Not saved yet: the phone number, as it will be saved.
      whatsapp: ph(g.whatsapp || g.phone),
      email: g.email ?? "",
    })),
    bloodType: m.bloodType ?? "",
    allergies: m.allergies ?? "",
    conditions: m.conditions ?? "",
    medication: m.medication ?? "",
    emergencyName: m.emergencyName ?? "",
    emergencyPhone: ph(m.emergencyPhone),
    regNumber: p.registration.regNumber,
    joinDate: p.registration.joinDate,
    notes: p.registration.notes ?? "",
    position: s.position ?? "",
    side: s.side ?? "",
    jersey: str(s.jersey),
    heightCm: str(s.heightCm),
    weightKg: str(s.weightKg),
    level: s.level ?? "",
    extra: s.extra ?? "",
  };
}

function toArgs(f: FormState) {
  const o = (s: string) => (s.trim() === "" ? undefined : s.trim());
  const n = (s: string) => (s.trim() === "" ? undefined : Number(s));
  return {
    person: {
      firstName: f.firstName,
      middleName: o(f.middleName),
      lastName: f.lastName,
      otherName: o(f.otherName),
      birthDate: f.birthDate,
      gender: (f.gender || "male") as "male" | "female",
      nationality: o(f.nationality),
      phone: o(f.phone),
      email: o(f.email),
      idNumber: o(f.idNumber),
      guardians: f.guardians
        .map((g) => ({
          name: g.name.trim(),
          relation: o(g.relation),
          phone: o(g.phone),
          whatsapp: o(g.whatsapp),
          email: o(g.email),
        }))
        .filter((g) => g.name || g.phone || g.whatsapp || g.email),
      medical: {
        bloodType: o(f.bloodType),
        allergies: o(f.allergies),
        conditions: o(f.conditions),
        medication: o(f.medication),
        emergencyName: o(f.emergencyName),
        emergencyPhone: o(f.emergencyPhone),
      },
    },
    registration: {
      regNumber: o(f.regNumber),
      joinDate: f.joinDate,
      notes: o(f.notes),
      sport: {
        position: o(f.position),
        side: f.side || undefined,
        jersey: n(f.jersey),
        heightCm: n(f.heightCm),
        weightKg: n(f.weightKg),
        level: f.level || undefined,
        extra: o(f.extra),
      },
    },
  };
}

/** Uploads a cropped photo and attaches it to the player. */
function useSavePhoto(academyId: Id<"academies">) {
  const uploadUrl = useMutation(api.players.photoUploadUrl);
  const setPhoto = useMutation(api.players.setPhoto);
  return async (registrationId: Id<"registrations">, p: CroppedPhoto) => {
    const put = async (blob: Blob) => {
      const url = await uploadUrl({ academyId });
      const res = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": blob.type },
        body: blob,
      });
      return ((await res.json()) as { storageId: Id<"_storage"> }).storageId;
    };
    const [photo, thumb] = await Promise.all([put(p.photo), put(p.thumb)]);
    await setPhoto({ registrationId, photo, thumb });
  };
}

export function PlayerForm({
  academy,
  registrationId,
}: {
  academy: Academy;
  registrationId?: Id<"registrations">;
}) {
  const { t, lang } = useI18n();
  const navigate = useNavigate();
  // Opened from the list's ⋮ menu: saving or going back returns to the list.
  const fromList = (useLocation().state as { from?: string } | null)?.from === "list";
  const profile = useQuery(
    api.players.get,
    registrationId ? { registrationId } : "skip",
  );
  const register = useMutation(api.players.register);
  const update = useMutation(api.players.update);
  const savePhoto = useSavePhoto(academy._id);
  const [f, setF] = useState<FormState>(blank);
  const [loaded, setLoaded] = useState(!registrationId);
  const [photo, setPhoto] = useState<CroppedPhoto | null>(null);
  const [picking, setPicking] = useState(false);
  const [usePerson, setUsePerson] = useState<{
    id: Id<"people">;
    name: string;
  } | null>(null);
  const [dismissed, setDismissed] = useState<string[]>([]);
  const { busy, error, run } = useAction();
  const form = sportForm(academy.sport);

  useEffect(() => {
    if (profile && !loaded) {
      setF(fromProfile(profile, academy.country));
      setLoaded(true);
    }
  }, [profile, loaded]);

  // Is this someone already in UniAcademy? (only while registering)
  const matchArgs = useDeferredValue(
    !registrationId && f.firstName.trim() && f.lastName.trim() && f.birthDate
      ? {
          academyId: academy._id,
          firstName: f.firstName,
          lastName: f.lastName,
          birthDate: f.birthDate,
          idNumber: f.idNumber || undefined,
          phone: f.phone || undefined,
          guardianPhones: f.guardians.map((g) => g.phone).filter(Boolean),
        }
      : null,
  );
  const matches = useQuery(api.players.findMatches, matchArgs ?? "skip");
  const suggestions = (matches ?? []).filter(
    (m) => !dismissed.includes(m.personId) && m.personId !== usePerson?.id,
  );

  const set =
    <K extends keyof FormState>(k: K) =>
    (
      e: React.ChangeEvent<
        HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement
      >,
    ) =>
      setF((old) => ({ ...old, [k]: e.target.value }));
  const setGuardian = (i: number, k: keyof Guardian, value: string) =>
    setF((old) => ({
      ...old,
      guardians: old.guardians.map((g, j) =>
        j !== i
          ? g
          : // WhatsApp follows the phone while it's empty or the same number.
            k === "phone" && (!g.whatsapp || g.whatsapp === g.phone)
            ? { ...g, phone: value, whatsapp: value }
            : { ...g, [k]: value },
      ),
    }));

  const lists = useNoEnterSubmitFromLists();

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (lists.skip()) return;
    run(async () => {
      const args = toArgs(f);
      let id = registrationId;
      if (id) await update({ registrationId: id, ...args });
      else
        id = await register({
          academyId: academy._id,
          ...args,
          usePersonId: usePerson?.id,
        });
      if (photo) await savePhoto(id, photo);
      // Editing: back to that player (or the list, if it came from there). Registering: back to the list.
      navigate(
        registrationId && !fromList
          ? `/a/${academy._id}/players/${id}`
          : `/a/${academy._id}/players`,
      );
    });
  };

  if (registrationId && !loaded) return <div className="muted">…</div>;
  const name = (o: { en: string; ar: string }) => o[lang];
  const currentPhoto = photo?.previewUrl ?? profile?.photoUrl ?? null;

  return (
    <form onSubmit={submit} onKeyDown={lists.onKeyDown} className="stack">
      <div className="row wrap">
        <Link
          to={
            registrationId && !fromList
              ? `/a/${academy._id}/players/${registrationId}`
              : `/a/${academy._id}/players`
          }
          className="link"
        >
          {lang === "ar" ? "›" : "‹"}{" "}
          {registrationId && !fromList ? t("backToPlayer") : t("players")}
        </Link>
      </div>
      <h1>{registrationId ? t("editPlayer") : t("registerPlayer")}</h1>

      {suggestions.map((m) => (
        <Card key={m.personId} className="match-card">
          <div className="list-row">
            <Avatar url={m.thumbUrl} name={m.name} size={56} />
            <div className="list-main">
              <strong>{t("samePerson")}</strong>
              <div>
                {m.name} · {t("born", { year: m.birthYear })}
                {m.phoneEnding && (
                  <> · {t("phoneEnding", { digits: m.phoneEnding })}</>
                )}
              </div>
              <div className="muted small">
                {m.registrationHere ? t("alreadyHere") : t("samePersonHint")}
              </div>
            </div>
            <div className="list-side">
              {m.registrationHere ? (
                <Link
                  className="btn btn-primary"
                  to={`/a/${academy._id}/players/${m.registrationHere}`}
                >
                  {t("openPlayer")}
                </Link>
              ) : (
                <Button
                  type="button"
                  kind="primary"
                  onClick={() => setUsePerson({ id: m.personId, name: m.name })}
                >
                  {t("useRecord")}
                </Button>
              )}
              <Button
                type="button"
                onClick={() => setDismissed((d) => [...d, m.personId])}
              >
                {t("differentPerson")}
              </Button>
            </div>
          </div>
        </Card>
      ))}
      {usePerson && (
        <Card className="match-card">
          <div className="list-row">
            <div className="list-main">
              <strong>{t("linkedTo", { name: usePerson.name })}</strong>
              <div className="muted small">{t("linkedHint")}</div>
            </div>
            <Button type="button" onClick={() => setUsePerson(null)}>
              {t("undo")}
            </Button>
          </div>
        </Card>
      )}

      <Card title={t("basics")}>
        <div className="form-photo">
          <button
            type="button"
            className="photo-button"
            onClick={() => setPicking(true)}
            aria-label={t("photo")}
          >
            {currentPhoto ? (
              <img src={currentPhoto} alt="" />
            ) : (
              <span>
                📷
                <br />
                {t("addPhoto")}
              </span>
            )}
          </button>
          <div className="grid2 grow">
            <Field label={`${t("firstName")} *`}>
              <input
                value={f.firstName}
                onChange={set("firstName")}
                required
                maxLength={100}
                dir="auto"
                autoComplete="off"
              />
            </Field>
            <Field label={t("middleName")}>
              <input
                value={f.middleName}
                onChange={set("middleName")}
                maxLength={100}
                dir="auto"
                autoComplete="off"
              />
            </Field>
            <Field label={`${t("lastName")} *`}>
              <input
                value={f.lastName}
                onChange={set("lastName")}
                required
                maxLength={100}
                dir="auto"
                autoComplete="off"
              />
            </Field>
            <Field label={t("otherName")} hint={t("otherNameHint")}>
              <input
                value={f.otherName}
                onChange={set("otherName")}
                maxLength={200}
                dir="auto"
                autoComplete="off"
              />
            </Field>
          </div>
        </div>
        <div className="grid2">
          <Field label={`${t("birthDate")} *`}>
            <input
              type="date"
              value={f.birthDate}
              onChange={set("birthDate")}
              required
              max={today()}
            />
          </Field>
          <Field label={`${t("gender")} *`}>
            <select value={f.gender} onChange={set("gender")} required>
              <option value="" disabled>
                —
              </option>
              <option value="male">{t("male")}</option>
              <option value="female">{t("female")}</option>
            </select>
          </Field>
          <Field label={t("nationality")}>
            <input
              value={f.nationality}
              onChange={set("nationality")}
              maxLength={60}
              dir="auto"
            />
          </Field>
          <Field label={t("idNumber")}>
            <input
              value={f.idNumber}
              onChange={set("idNumber")}
              maxLength={40}
              dir="ltr"
            />
          </Field>
        </div>
      </Card>

      <Card title={t("contactGuardians")}>
        <div className="grid2">
          <Field label={t("playerPhone")}>
            <PhoneInput value={f.phone} onChange={(v) => setF((o) => ({ ...o, phone: v }))} country={academy.country} />
          </Field>
          <Field label={t("playerEmail")}>
            <input
              type="email"
              value={f.email}
              onChange={set("email")}
              dir="ltr"
            />
          </Field>
        </div>
        {f.guardians.map((g, i) => (
          <div key={i} className="guardian">
            <div className="row">
              <h3 className="grow">{t("guardianN", { n: String(i + 1) })}</h3>
              <Button
                type="button"
                kind="ghost"
                onClick={() =>
                  setF((o) => ({
                    ...o,
                    guardians: o.guardians.filter((_, j) => j !== i),
                  }))
                }
              >
                {t("remove")}
              </Button>
            </div>
            <div className="grid2">
              <Field label={t("guardianName")}>
                <input
                  value={g.name}
                  onChange={(e) => setGuardian(i, "name", e.target.value)}
                  dir="auto"
                />
              </Field>
              <Field label={t("relation")}>
                <input
                  value={g.relation}
                  onChange={(e) => setGuardian(i, "relation", e.target.value)}
                  list="relations"
                  dir="auto"
                />
              </Field>
              <Field label={t("phone")}>
                <PhoneInput value={g.phone} onChange={(v) => setGuardian(i, "phone", v)} country={academy.country} />
              </Field>
              <Field label={t("whatsapp")} hint={t("whatsappHint")}>
                <PhoneInput value={g.whatsapp} onChange={(v) => setGuardian(i, "whatsapp", v)} country={academy.country} />
              </Field>
              <Field label={t("email")}>
                <input
                  type="email"
                  value={g.email}
                  onChange={(e) => setGuardian(i, "email", e.target.value)}
                  dir="ltr"
                />
              </Field>
            </div>
          </div>
        ))}
        <datalist id="relations">
          {(
            [
              "father",
              "mother",
              "brother",
              "sister",
              "uncle_father",
              "uncle_mother",
              "aunt_father",
              "aunt_mother",
              "grandfather",
              "grandmother",
              "guardian",
            ] as const
          ).map((r) => (
            <option key={r} value={t(`rel_${r}` as Key)} />
          ))}
        </datalist>
        {f.guardians.length < 4 && (
          <Button
            type="button"
            onClick={() =>
              setF((o) => ({
                ...o,
                guardians: [
                  ...o.guardians,
                  { name: "", relation: "", phone: "", whatsapp: "", email: "" },
                ],
              }))
            }
          >
            + {t("addGuardian")}
          </Button>
        )}
      </Card>

      <Card title={t("sportDetails")}>
        <div className="grid2">
          <Field label={t("position")}>
            <input
              value={f.position}
              onChange={set("position")}
              list="positions"
              dir="auto"
              maxLength={60}
            />
            <datalist id="positions">
              {form.positions.map((pos) => (
                <option key={pos.en} value={name(pos)} />
              ))}
            </datalist>
          </Field>
          {form.side && (
            <Field
              label={
                form.side === "foot" ? t("preferredFoot") : t("preferredHand")
              }
            >
              <select value={f.side} onChange={set("side")}>
                <option value="">—</option>
                <option value="right">{t("right")}</option>
                <option value="left">{t("left")}</option>
                <option value="both">{t("both")}</option>
              </select>
            </Field>
          )}
          {form.jersey && (
            <Field label={t("jersey")}>
              <input
                type="number"
                min={0}
                max={999}
                value={f.jersey}
                onChange={set("jersey")}
              />
            </Field>
          )}
          {form.extra && (
            <Field label={name(form.extra.label)}>
              {form.extra.options ? (
                <select value={f.extra} onChange={set("extra")}>
                  <option value="">—</option>
                  {form.extra.options.map((o) => (
                    <option key={o.en} value={name(o)}>
                      {name(o)}
                    </option>
                  ))}
                  {f.extra &&
                    !form.extra.options.some((o) => name(o) === f.extra) && (
                      <option value={f.extra}>{f.extra}</option>
                    )}
                </select>
              ) : (
                <input
                  value={f.extra}
                  onChange={set("extra")}
                  dir="auto"
                  maxLength={60}
                />
              )}
            </Field>
          )}
          <Field label={t("heightCm")}>
            <input
              type="number"
              min={40}
              max={250}
              step="0.1"
              value={f.heightCm}
              onChange={set("heightCm")}
            />
          </Field>
          <Field label={t("weightKg")}>
            <input
              type="number"
              min={8}
              max={250}
              step="0.1"
              value={f.weightKg}
              onChange={set("weightKg")}
            />
          </Field>
          <Field label={t("level")}>
            <select value={f.level} onChange={set("level")}>
              <option value="">—</option>
              {(["beginner", "intermediate", "advanced", "elite"] as const).map(
                (l) => (
                  <option key={l} value={l}>
                    {t(`level_${l}` as Key)}
                  </option>
                ),
              )}
            </select>
          </Field>
        </div>
      </Card>

      <Card title={t("medicalAdmin")}>
        <div className="grid2">
          <Field label={t("bloodType")}>
            <select value={f.bloodType} onChange={set("bloodType")}>
              <option value="">—</option>
              {["A+", "A-", "B+", "B-", "AB+", "AB-", "O+", "O-"].map((b) => (
                <option key={b} value={b}>
                  {b}
                </option>
              ))}
            </select>
          </Field>
          <Field label={t("allergies")}>
            <input
              value={f.allergies}
              onChange={set("allergies")}
              dir="auto"
              maxLength={500}
            />
          </Field>
          <Field label={t("conditions")}>
            <input
              value={f.conditions}
              onChange={set("conditions")}
              dir="auto"
              maxLength={500}
            />
          </Field>
          <Field label={t("medication")}>
            <input
              value={f.medication}
              onChange={set("medication")}
              dir="auto"
              maxLength={500}
            />
          </Field>
          <Field label={t("emergencyName")} hint={t("emergencyHint")}>
            <input
              value={f.emergencyName}
              onChange={set("emergencyName")}
              dir="auto"
            />
          </Field>
          <Field label={t("emergencyPhone")}>
            <PhoneInput value={f.emergencyPhone} onChange={(v) => setF((o) => ({ ...o, emergencyPhone: v }))} country={academy.country} />
          </Field>
        </div>
      </Card>

      <Card title={t("registration")}>
        <div className="grid2">
          <Field
            label={t("regNumber")}
            hint={registrationId ? undefined : t("regNumberAuto")}
          >
            <input
              value={f.regNumber}
              onChange={(e) =>
                setF((o) => ({ ...o, regNumber: e.target.value.toUpperCase() }))
              }
              dir="ltr"
              maxLength={20}
              placeholder={`${academy.regPrefix}-0001`}
            />
          </Field>
          <Field label={`${t("joinDate")} *`}>
            <input
              type="date"
              value={f.joinDate}
              onChange={set("joinDate")}
              required
            />
          </Field>
          <Field label={t("notes")}>
            <textarea
              value={f.notes}
              onChange={set("notes")}
              rows={3}
              dir="auto"
              maxLength={2000}
            />
          </Field>
        </div>
      </Card>

      <div className="row end sticky-save">
        {error && <span className="error">{error}</span>}
        <Button type="submit" kind="primary" disabled={busy}>
          {busy
            ? t("working")
            : registrationId
              ? t("save")
              : t("registerPlayer")}
        </Button>
      </div>
      {picking && (
        <PhotoPicker
          onClose={() => setPicking(false)}
          onDone={(p) => {
            setPhoto(p);
            setPicking(false);
          }}
        />
      )}
    </form>
  );
}

// ---------------------------------------------------------------- profile

export function PlayerProfile({
  academy,
  registrationId,
}: {
  academy: Academy;
  registrationId: Id<"registrations">;
}) {
  const { t, lang, date } = useI18n();
  const navigate = useNavigate();
  const p = useQuery(api.players.get, { registrationId });
  const archive = useMutation(api.players.archive);
  const remove = useMutation(api.players.remove);
  const savePhoto = useSavePhoto(academy._id);
  const setPhotoMutation = useMutation(api.players.setPhoto);
  const [picking, setPicking] = useState(false);
  const [viewing, setViewing] = useState(false);
  const { busy, error, run } = useAction();
  if (p === undefined) return <div className="muted">…</div>;
  const r = p.registration;
  const s = r.sport;
  const form = sportForm(academy.sport);
  const archived = r.archivedAt !== undefined;
  const dash = (v: string | number | undefined | null) =>
    v === undefined || v === null || v === "" ? "—" : String(v);
  const fmt = (d: string) => date(new Date(`${d}T00:00:00`).getTime());

  return (
    <div className="stack">
      <Link to={`/a/${academy._id}/players`} className="link">
        {lang === "ar" ? "›" : "‹"} {t("players")}
      </Link>
      <Card className="profile-head">
        <div className="profile-top">
          <button
            type="button"
            className="profile-photo"
            // With a photo: show it large. Without one: add one (if allowed).
            onClick={() => (p.photoUrl ? setViewing(true) : p.canEdit && setPicking(true))}
            disabled={!p.photoUrl && !p.canEdit}
            aria-label={p.photoUrl ? t("viewPhoto") : t("addPhoto")}
          >
            {p.photoUrl ? (
              <img src={p.photoUrl} alt="" />
            ) : (
              <span>{p.person.firstName.slice(0, 1)}</span>
            )}
          </button>
          <div className="list-main">
            <h1>
              {p.person.firstName} {p.person.middleName} {p.person.lastName}
            </h1>
            {p.person.otherName && (
              <div className="muted">{p.person.otherName}</div>
            )}
            <div className="row wrap profile-tags">
              <span className="badge badge-accent">
                <bdi dir="ltr">{r.regNumber}</bdi>
              </span>
              <span className="badge">
                {t("ageYears", { n: String(p.age) })}
              </span>
              <span className="badge">
                {t(p.person.gender === "male" ? "male" : "female")}
              </span>
              {s.jersey !== undefined && (
                <span className="badge">#{s.jersey}</span>
              )}
              {archived && (
                <span className="badge badge-warn">{t("archivedBadge")}</span>
              )}
            </div>
          </div>
        </div>
        {p.canEdit && (
          <div className="row wrap profile-actions">
            <Link
              to={`/a/${academy._id}/players/${r._id}/edit`}
              className="btn btn-primary"
            >
              {t("edit")}
            </Link>
            <Button
              disabled={busy}
              onClick={() =>
                run(() =>
                  archive({ registrationId: r._id, archived: !archived }),
                )
              }
            >
              {archived ? t("restore") : t("archive")}
            </Button>
            {p.photoUrl && (
              <Button
                kind="ghost"
                disabled={busy}
                onClick={() =>
                  run(() =>
                    setPhotoMutation({
                      registrationId: r._id,
                      photo: null,
                      thumb: null,
                    }),
                  )
                }
              >
                {t("removePhoto")}
              </Button>
            )}
            {p.canDelete && (
              <Button
                kind="ghost"
                disabled={busy}
                onClick={() =>
                  confirm(
                    t("deletePlayerConfirm", {
                      name: `${p.person.firstName} ${p.person.lastName}`,
                    }),
                  ) &&
                  run(async () => {
                    await remove({ registrationId: r._id });
                    navigate(`/a/${academy._id}/players`);
                  })
                }
              >
                {t("deletePlayer")}
              </Button>
            )}
          </div>
        )}
        {error && <div className="error">{error}</div>}
      </Card>

      <div className="profile-grid">
        <Card title={t("basics")}>
          <dl className="details">
            <Row k={t("birthDate")} v={fmt(p.person.birthDate)} />
            <Row k={t("nationality")} v={dash(p.person.nationality)} />
            <Row k={t("idNumber")} v={dash(p.person.idNumber)} ltr />
          </dl>
        </Card>
        <Card title={t("contactGuardians")}>
          <dl className="details">
            <Row k={t("playerPhone")} v={dash(p.person.phone && showPhone(p.person.phone, academy.country))} ltr />
            <Row k={t("playerEmail")} v={dash(p.person.email)} ltr />
          </dl>
          {p.person.guardians.map((g, i) => (
            <div key={i} className="guardian-view">
              <strong>{g.name}</strong>{" "}
              {g.relation && <span className="muted">({g.relation})</span>}
              {g.phone && (
                <div>
                  <a href={`tel:${telTarget(g.phone, academy.country)}`} dir="ltr">
                    {showPhone(g.phone, academy.country)}
                  </a>
                </div>
              )}
              {(g.whatsapp || g.phone) && (
                <div>
                  <a href={waLink(g.whatsapp || g.phone || "", academy.country)} target="_blank" rel="noreferrer">
                    {t("whatsapp")}
                    {g.whatsapp && g.whatsapp !== g.phone && (
                      <>
                        {": "}
                        <bdi dir="ltr">{showPhone(g.whatsapp, academy.country)}</bdi>
                      </>
                    )}
                  </a>
                </div>
              )}
              {g.email && (
                <div dir="ltr" className="muted small">
                  {g.email}
                </div>
              )}
            </div>
          ))}
        </Card>
        <Card title={t("sportDetails")}>
          <dl className="details">
            <Row k={t("position")} v={dash(s.position)} />
            {form.side && (
              <Row
                k={
                  form.side === "foot" ? t("preferredFoot") : t("preferredHand")
                }
                v={s.side ? t(s.side) : "—"}
              />
            )}
            {form.extra && <Row k={form.extra.label[lang]} v={dash(s.extra)} />}
            <Row k={t("heightCm")} v={dash(s.heightCm)} />
            <Row k={t("weightKg")} v={dash(s.weightKg)} />
            <Row
              k={t("level")}
              v={s.level ? t(`level_${s.level}` as Key) : "—"}
            />
          </dl>
        </Card>
        {p.person.medical && (
          <Card title={t("medicalAdmin")}>
            <dl className="details">
              <Row
                k={t("bloodType")}
                v={dash(p.person.medical.bloodType)}
                ltr
              />
              <Row k={t("allergies")} v={dash(p.person.medical.allergies)} />
              <Row k={t("conditions")} v={dash(p.person.medical.conditions)} />
              <Row k={t("medication")} v={dash(p.person.medical.medication)} />
              <Row
                k={t("emergencyName")}
                v={dash(p.person.medical.emergencyName)}
              />
              <Row
                k={t("emergencyPhone")}
                v={dash(p.person.medical.emergencyPhone && showPhone(p.person.medical.emergencyPhone, academy.country))}
                ltr
              />
            </dl>
          </Card>
        )}
        <Card title={t("registration")}>
          <dl className="details">
            <Row k={t("joinDate")} v={fmt(r.joinDate)} />
            <Row k={t("notes")} v={dash(r.notes)} />
          </dl>
        </Card>
      </div>
      <PlayerTeams academy={academy} registrationId={r._id} />
      <Evaluations academy={academy} registrationId={r._id} />
      <p className="muted small">
        {t("lastChanged", { date: date(p.lastChange.at) })}{" "}
        {p.lastChange.by ? t("byName", { name: p.lastChange.by }) : ""}
      </p>
      {viewing && p.photoUrl && (
        <PhotoViewer
          url={p.photoUrl}
          name={`${p.person.firstName} ${p.person.lastName}`}
          onClose={() => setViewing(false)}
          onChange={
            p.canEdit
              ? () => {
                  setViewing(false);
                  setPicking(true);
                }
              : undefined
          }
        />
      )}
      {picking && (
        <PhotoPicker
          onClose={() => setPicking(false)}
          onDone={(photo) => {
            setPicking(false);
            run(() => savePhoto(r._id, photo));
          }}
        />
      )}
    </div>
  );
}

/** A player's photo, large, over the page. Esc, ✕ or a click outside closes it. */
function PhotoViewer({ url, name, onClose, onChange }: { url: string; name: string; onClose: () => void; onChange?: () => void }) {
  const { t } = useI18n();
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    document.body.classList.add("no-scroll");
    return () => {
      window.removeEventListener("keydown", onKey);
      document.body.classList.remove("no-scroll");
    };
  }, [onClose]);
  return (
    <div className="photo-viewer" role="dialog" aria-label={name} onMouseDown={onClose}>
      <button type="button" className="photo-viewer-close" aria-label={t("close")} onClick={onClose}>
        ✕
      </button>
      <figure onMouseDown={(e) => e.stopPropagation()}>
        <img src={url} alt={name} />
        <figcaption>
          <span dir="auto">{name}</span>
          {onChange && (
            <Button kind="plain" onClick={onChange}>
              {t("changePhoto")}
            </Button>
          )}
        </figcaption>
      </figure>
    </div>
  );
}

function Row({ k, v, ltr }: { k: string; v: string; ltr?: boolean }) {
  return (
    <div>
      <dt>{k}</dt>
      <dd dir={ltr ? "ltr" : "auto"} className={v === "—" ? "muted" : ""}>
        {v}
      </dd>
    </div>
  );
}
