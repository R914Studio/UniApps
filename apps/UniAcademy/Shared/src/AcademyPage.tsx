// Inside an academy: its header in the academy's colours, and the tabs
// Overview, Players, Teams, Schedule, Staff, Settings. Players, Teams and
// Schedule arrive in the next steps.
import { useMutation, useQuery } from "convex/react";
import { useEffect, useState, type CSSProperties } from "react";
import { Link, NavLink, useNavigate, useParams } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Id } from "../../Backend/convex/_generated/dataModel";
import { useI18n, type Key } from "./i18n";
import { FONTS } from "./fonts";
import { LOOKS, mix, previewVars, type Look } from "./theme";
import { EvalTemplates } from "./EvalTemplates";
import { VenuesSection } from "./Places";
import { PlayerColumnsSection } from "./PlayerColumns";
import { PlayerForm, PlayerProfile, PlayersList } from "./Players";
import { TeamPage, TeamsList } from "./Teams";
import { Button, Card, CountrySelect, Field, countryName, textOn, useAction } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;

export const TABS = ["overview", "players", "teams", "schedule", "staff", "settings"] as const;
export type Tab = (typeof TABS)[number];
/** The sections in the tab bar and menu (the overview opens from the academy's name). */
export const MENU_TABS = TABS.filter((x) => x !== "overview");
/** Sections that arrive in the next steps. */
export const SOON: Tab[] = ["schedule"];

export function tabPath(academyId: string, tab: Tab): string {
  return tab === "overview" ? `/a/${academyId}` : `/a/${academyId}/${tab}`;
}

export function AcademyPage() {
  const { t, lang } = useI18n();
  const params = useParams();
  const academyId = params.academyId as Id<"academies">;
  // /a/:academyId/<tab>/<more…>, e.g. players/new or players/<id>/edit
  const [first, second, third] = (params["*"] ?? "").split("/");
  const tab = (TABS.includes(first as Tab) ? first : "overview") as Tab;
  const academy = useQuery(api.academies.get, { academyId });
  if (academy === undefined) return <main className="page muted">…</main>;
  const canEdit = academy.role === "owner" || academy.role === "admin";
  return (
    <div className="academy">
      <main className="page">
        {tab === "overview" && <Overview academy={academy} canEdit={canEdit} />}
        {tab === "players" &&
          (second === "new" ? (
            <PlayerForm academy={academy} />

          ) : second && third === "edit" ? (
            <PlayerForm academy={academy} registrationId={second as Id<"registrations">} />
          ) : second ? (
            <PlayerProfile academy={academy} registrationId={second as Id<"registrations">} />
          ) : (
            <PlayersList academy={academy} />
          ))}
        {tab === "teams" && (second ? <TeamPage academy={academy} teamId={second as Id<"teams">} /> : <TeamsList academy={academy} />)}
        {SOON.includes(tab) && (
          <Card>
            <p className="muted">{t("comingSoon")}</p>
          </Card>
        )}
        {tab === "staff" && <Staff academy={academy} />}
        {tab === "settings" && <Settings academy={academy} canEdit={canEdit} />}
      </main>
    </div>
  );
}

/** The academy's logo, with Upload / Change and Remove for those who edit the academy. */
function LogoEditor({ academy, canEdit }: { academy: Academy; canEdit: boolean }) {
  const { t } = useI18n();
  const uploadUrl = useMutation(api.academies.logoUploadUrl);
  const setLogo = useMutation(api.academies.setLogo);
  const { busy, error, run } = useAction();
  if (!canEdit && !academy.logoUrl) return null;

  const onLogo = (input: HTMLInputElement) => {
    const file = input.files?.[0];
    input.value = ""; // so picking the same file again still counts
    if (!file) return;
    run(async () => {
      const url = await uploadUrl({ academyId: academy._id });
      const res = await fetch(url, { method: "POST", headers: { "Content-Type": file.type }, body: file });
      if (!res.ok) throw new Error(t("logoFailed"));
      const { storageId } = (await res.json()) as { storageId: Id<"_storage"> };
      await setLogo({ academyId: academy._id, storageId });
    });
  };

  return (
    <div className="logo-editor">
      {academy.logoUrl ? (
        <img src={academy.logoUrl} alt={t("logo")} className="academy-logo big" />
      ) : (
        <div className="academy-logo big placeholder">{academy.name.slice(0, 1)}</div>
      )}
      {canEdit && (
        <div className="logo-editor-side">
          <div className="row">
            <label className={`btn btn-plain ${busy ? "disabled" : ""}`}>
              {busy ? t("working") : academy.logoUrl ? t("changeLogo") : t("uploadLogo")}
              <input type="file" accept="image/png,image/jpeg,image/webp,image/svg+xml" hidden disabled={busy} onChange={(e) => onLogo(e.currentTarget)} />
            </label>
            {academy.logoUrl && (
              <Button kind="ghost" disabled={busy} onClick={() => run(() => setLogo({ academyId: academy._id, storageId: null }))}>
                {t("removeLogo")}
              </Button>
            )}
          </div>
          <p className="field-hint">{t("logoHint")}</p>
          {error && <div className="error">{error}</div>}
        </div>
      )}
    </div>
  );
}

function Overview({ academy, canEdit }: { academy: Academy; canEdit: boolean }) {
  const { t, lang } = useI18n();
  // Phone numbers, emails and links always read left to right; typed text
  // (description, address) follows its own language.
  const rows: [Key, string | undefined, "ltr" | "auto"][] = [
    ["description", academy.description, "auto"],
    ["founded", academy.founded, "auto"],
    ["phone", academy.phone, "ltr"],
    ["email", academy.email, "ltr"],
    ["website", academy.website, "ltr"],
    ["address", [academy.address, academy.city].filter(Boolean).join(", ") || undefined, "auto"],
    ["country", countryName(academy.country, lang), "auto"],
  ];
  return (
    <Card title={t("details")}>
      <LogoEditor academy={academy} canEdit={canEdit} />
      <dl className="details">
        {rows.map(([k, v, dir]) => (
          <div key={k}>
            <dt>{t(k)}</dt>
            <dd className={v ? "" : "muted"} dir={v ? dir : undefined}>{v || t("notSet")}</dd>
          </div>
        ))}
        {academy.social && academy.social.length > 0 && (
          <div>
            <dt>{t("social")}</dt>
            <dd>
              {academy.social.map((s) => (
                <div key={s} dir="ltr">
                  {s}
                </div>
              ))}
            </dd>
          </div>
        )}
      </dl>
    </Card>
  );
}

function Staff({ academy }: { academy: Academy }) {
  const { t, date } = useI18n();
  const data = useQuery(api.staff.list, { academyId: academy._id });
  const me = useQuery(api.users.me);
  const invite = useMutation(api.staff.invite);
  const cancelInvite = useMutation(api.staff.cancelInvite);
  const changeRole = useMutation(api.staff.changeRole);
  const remove = useMutation(api.staff.remove);
  const transfer = useMutation(api.staff.transferOwnership);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<"admin" | "coach" | "registrar" | "viewer">("coach");
  const { busy, error, run } = useAction();
  if (!data) return <div className="muted">…</div>;
  const manages = data.myRole === "owner" || data.myRole === "admin";
  const isOwner = data.myRole === "owner";
  const grantable = (["admin", "coach", "registrar", "viewer"] as const).filter((r) => r !== "admin" || isOwner);

  return (
    <div className="stack">
      {manages && (
        <Card title={t("inviteStaff")}>
          <form
            className="invite-form"
            onSubmit={(e) => {
              e.preventDefault();
              run(async () => {
                await invite({ academyId: academy._id, email, role });
                setEmail("");
              });
            }}
          >
            <input className="grow" type="email" dir="ltr" placeholder={t("email")} value={email} onChange={(e) => setEmail(e.target.value)} required />
            <select value={role} onChange={(e) => setRole(e.target.value as typeof role)}>
              {grantable.map((r) => (
                <option key={r} value={r}>
                  {t(`role_${r}` as Key)}
                </option>
              ))}
            </select>
            <Button kind="primary" disabled={busy}>
              {t("invite")}
            </Button>
          </form>
          <p className="field-hint">
            <strong>{t(`role_${role}` as Key)}:</strong> {t(`roleHelp_${role}` as Key)}. {t("inviteHelp")}
          </p>
          {error && <div className="error">{error}</div>}
          {data.invites.length > 0 && (
            <>
              <h3>{t("pendingInvites")}</h3>
              {data.invites.map((i) => (
                <div key={i._id} className="list-row">
                  <span className="list-main" dir="ltr">
                    {i.email}
                  </span>
                  <div className="list-side">
                    <span className="badge">{t(`role_${i.role}` as Key)}</span>
                    <span className="muted small">{t("expires", { date: date(i.expiresAt) })}</span>
                    <Button kind="ghost" onClick={() => run(() => cancelInvite({ inviteId: i._id }))}>
                      {t("cancel")}
                    </Button>
                  </div>
                </div>
              ))}
            </>
          )}
        </Card>
      )}
      <Card title={t("staff")}>
        {data.members.map((m) => {
          const self = m.userId === me?._id;
          const editable = manages && !self && m.role !== "owner" && (m.role !== "admin" || isOwner);
          return (
            <div key={m._id} className="list-row member">
              <div className="avatar">{(m.name || m.email).slice(0, 1).toUpperCase()}</div>
              <div className="list-main">
                <div>
                  {m.name || m.email} {self && <span className="muted">({t("you")})</span>}
                </div>
                {m.name && (
                  <div className="muted small ellipsis" dir="ltr">
                    {m.email}
                  </div>
                )}
              </div>
              <div className="list-side">
              {editable ? (
                <select value={m.role} onChange={(e) => run(() => changeRole({ membershipId: m._id, role: e.target.value as typeof role }))}>
                  {grantable.map((r) => (
                    <option key={r} value={r}>
                      {t(`role_${r}` as Key)}
                    </option>
                  ))}
                </select>
              ) : (
                <span className={`badge ${m.role === "owner" ? "badge-accent" : ""}`}>{t(`role_${m.role}` as Key)}</span>
              )}
              {isOwner && m.role === "admin" && (
                <Button kind="ghost" onClick={() => confirm(t("makeOwnerConfirm", { name: m.name || m.email })) && run(() => transfer({ academyId: academy._id, membershipId: m._id }))}>
                  {t("makeOwner")}
                </Button>
              )}
              {editable && (
                <Button kind="ghost" onClick={() => run(() => remove({ membershipId: m._id }))}>
                  {t("remove")}
                </Button>
              )}
              </div>
            </div>
          );
        })}
      </Card>
    </div>
  );
}

function Settings({ academy, canEdit }: { academy: Academy; canEdit: boolean }) {
  const { t, lang } = useI18n();
  const navigate = useNavigate();
  const sports = useQuery(api.academies.sports) ?? [];
  const update = useMutation(api.academies.update);
  const removeAcademy = useMutation(api.academies.remove);
  const leave = useMutation(api.staff.leave);
  const blank = () => ({
    name: academy.name,
    sport: academy.sport,
    description: academy.description ?? "",
    founded: academy.founded ?? "",
    phone: academy.phone ?? "",
    email: academy.email ?? "",
    website: academy.website ?? "",
    social: (academy.social ?? []).join("\n"),
    address: academy.address ?? "",
    city: academy.city ?? "",
    country: academy.country ?? "",
    primary: academy.colors.primary,
    secondary: academy.colors.secondary ?? mix(academy.colors.primary, academy.colors.accent, 0.35),
    accent: academy.colors.accent,
    theme: (academy.theme ?? "dark") as Look,
    font: academy.font ?? "",
    regPrefix: academy.regPrefix,
  });
  const [form, setForm] = useState(blank);
  const [saved, setSaved] = useState(false);
  const [confirmName, setConfirmName] = useState("");
  const { busy, error, run } = useAction();
  useEffect(() => setSaved(false), [form]);
  useEffect(() => {
    if (location.hash === "#templates") document.getElementById("templates")?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, []);
  const set = (k: keyof ReturnType<typeof blank>) => (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement>) =>
    setForm({ ...form, [k]: e.target.value });

  if (!canEdit) {
    return (
      <Card>
        <Button kind="danger" onClick={() => confirm(t("leaveConfirm", { academy: academy.name })) && run(async () => { await leave({ academyId: academy._id }); navigate("/"); })}>
          {t("leave")}
        </Button>
        {error && <div className="error">{error}</div>}
      </Card>
    );
  }

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      const { primary, secondary, accent, social, ...rest } = form;
      await update({ academyId: academy._id, ...rest, social: social.split("\n"), colors: { primary, secondary, accent } });
      setSaved(true);
    });
  };

  return (
    <div className="stack">
      <form onSubmit={save} className="stack">
        <Card title={t("details")}>
          <LogoEditor academy={academy} canEdit />
          <div className="grid2">
            <Field label={t("academyName")}>
              <input value={form.name} onChange={set("name")} required minLength={2} maxLength={80} />
            </Field>
            <Field label={t("sport")}>
              <select value={form.sport} onChange={set("sport")}>
                {sports.map((s) => (
                  <option key={s} value={s}>
                    {t(`sport_${s}` as Key)}
                  </option>
                ))}
              </select>
            </Field>
            <Field label={t("description")}>
              <textarea dir="auto" value={form.description} onChange={set("description")} rows={3} maxLength={500} />
            </Field>
            <Field label={t("founded")}>
              <input value={form.founded} onChange={set("founded")} maxLength={20} />
            </Field>
            <Field label={t("phone")}>
              <input type="tel" dir="ltr" value={form.phone} onChange={set("phone")} />
            </Field>
            <Field label={t("email")}>
              <input type="email" dir="ltr" value={form.email} onChange={set("email")} />
            </Field>
            <Field label={t("website")}>
              <input dir="ltr" value={form.website} onChange={set("website")} />
            </Field>
            <Field label={t("social")}>
              <textarea dir="ltr" value={form.social} onChange={set("social")} rows={3} />
            </Field>
            <Field label={t("address")}>
              <input dir="auto" value={form.address} onChange={set("address")} />
            </Field>
            <Field label={t("city")}>
              <input value={form.city} onChange={set("city")} />
            </Field>
            <Field label={t("country")} hint={t("countryHint")}>
              <CountrySelect value={form.country} onChange={(country) => setForm({ ...form, country })} />
            </Field>
            <Field label={t("regPrefix")} hint={t("regPrefixHint", { example: `${form.regPrefix}-0001` })}>
              <input dir="ltr" value={form.regPrefix} onChange={(e) => setForm({ ...form, regPrefix: e.target.value.toUpperCase().replace(/[^A-Z]/g, "").slice(0, 4) })} pattern="[A-Z]{2,4}" />
            </Field>
          </div>
        </Card>
        <Card title={t("colours")} className="anchor-colours">
          <div className="colour-fields">
            <Field label={t("primaryColour")}>
              <input type="color" value={form.primary} onChange={set("primary")} />
            </Field>
            <Field label={t("secondaryColour")}>
              <input type="color" value={form.secondary} onChange={set("secondary")} />
            </Field>
            <Field label={t("accentColour")}>
              <input type="color" value={form.accent} onChange={set("accent")} />
            </Field>
          </div>
          <h3>{t("look")}</h3>
          <p className="field-hint">{t("lookHint")}</p>
          <div className="look-grid" role="radiogroup" aria-label={t("look")}>
            {LOOKS.map((look) => (
              <button
                type="button"
                key={look}
                role="radio"
                aria-checked={form.theme === look}
                className={`look-option ${form.theme === look ? "active" : ""}`}
                onClick={() => setForm({ ...form, theme: look })}
              >
                <span className="look-name">{t(`look_${look}` as Key)}</span>
                <span className="look-mock" style={previewVars({ primary: form.primary, secondary: form.secondary, accent: form.accent }, look) as CSSProperties}>
                  <span className="look-mock-side">
                    <i />
                    <i className="on" />
                    <i />
                    <i />
                  </span>
                  <span className="look-mock-main">
                    <span className="look-mock-head" />
                    <span className="look-mock-card">
                      <b />
                      <i />
                      <i />
                      <u />
                    </span>
                  </span>
                </span>
              </button>
            ))}
          </div>
        </Card>
        <Card title={t("font")}>
          <p className="field-hint">{t("fontHint")}</p>
          <div className="font-grid">
            {FONTS.map((f) => (
              <button
                type="button"
                key={f.id}
                className={`font-option ${form.font === f.id ? "active" : ""}`}
                style={{ fontFamily: f.stack }}
                onClick={() => setForm({ ...form, font: f.id })}
                aria-pressed={form.font === f.id}
              >
                <span className="font-name">{f.name}</span>
                <span className="font-sample">Aa Bb 123</span>
                <span className="font-sample" dir="rtl">أكاديمية الصقور</span>
                {!f.arabic && <span className="field-hint">{t("fontEnglishOnly")}</span>}
              </button>
            ))}
          </div>
        </Card>
        <div className="row end sticky-save">
          {saved && <span className="muted">{t("saved")} ✓</span>}
          {error && <span className="error">{error}</span>}
          <Button kind="primary" disabled={busy}>
            {busy ? t("working") : t("save")}
          </Button>
        </div>
      </form>
      <PlayerColumnsSection academy={academy} />
      <VenuesSection academy={academy} />
      <EvalTemplates academy={academy} />
      {academy.role === "owner" ? (
        <Card title={t("dangerZone")} className="danger-card">
          <p className="muted">{t("deleteHint")}</p>
          <div className="row stack-phone">
            <input className="grow" value={confirmName} onChange={(e) => setConfirmName(e.target.value)} placeholder={academy.name} />
            <Button kind="danger" disabled={busy || confirmName.trim() !== academy.name} onClick={() => run(async () => { await removeAcademy({ academyId: academy._id, confirmName }); navigate("/"); })}>
              {t("delete")}
            </Button>
          </div>
        </Card>
      ) : (
        <Card>
          <Button kind="danger" onClick={() => confirm(t("leaveConfirm", { academy: academy.name })) && run(async () => { await leave({ academyId: academy._id }); navigate("/"); })}>
            {t("leave")}
          </Button>
        </Card>
      )}
    </div>
  );
}
