// Your academies, invitations waiting for you, and creating an academy.
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Id } from "../../Backend/convex/_generated/dataModel";
import { useI18n, type Key } from "./i18n";
import { fontStack } from "./fonts";
import { Button, Card, CountrySelect, Field, Modal, browserCountry, textOn, useAction } from "./ui";

export function Home() {
  const { t } = useI18n();
  const academies = useQuery(api.academies.mine);
  const invites = useQuery(api.staff.myInvites);
  const [creating, setCreating] = useState(false);

  return (
    <main className="page">
      {invites && invites.invites.length > 0 && <Invitations data={invites} />}
      <Card title={t("myAcademies")} actions={<Button kind="primary" onClick={() => setCreating(true)}>+ {t("newAcademy")}</Button>}>
        {academies === undefined ? (
          <div className="muted">…</div>
        ) : academies.length === 0 ? (
          <p className="muted">{t("noAcademies")}</p>
        ) : (
          <div className="academy-grid">
            {academies.map((a) => (
              <Link key={a._id} to={`/a/${a._id}`} className="academy-tile" style={{ background: a.colors.primary, color: textOn(a.colors.primary), borderColor: a.colors.accent, fontFamily: fontStack(a.font) }}>
                {a.logoUrl ? <img src={a.logoUrl} alt="" className="tile-logo" /> : <div className="tile-logo placeholder" style={{ background: a.colors.accent, color: textOn(a.colors.accent) }}>{a.name.slice(0, 1)}</div>}
                <div className="tile-name">{a.name}</div>
                <div className="tile-meta">
                  {t(`sport_${a.sport}` as Key)} · {t(`role_${a.role}` as Key)}
                </div>
              </Link>
            ))}
          </div>
        )}
      </Card>
      {creating && <CreateAcademy onClose={() => setCreating(false)} />}
    </main>
  );
}

function Invitations({ data }: { data: NonNullable<ReturnType<typeof useQuery<typeof api.staff.myInvites>>> }) {
  const { t } = useI18n();
  const answer = useMutation(api.staff.answerInvite);
  const navigate = useNavigate();
  const { busy, error, run } = useAction();
  return (
    <Card title={t("invitations")} className="invites">
      {!data.canAccept && <p className="error">{t("confirmEmailFirst")}</p>}
      {data.invites.map((i) => (
        <div key={i._id} className="list-row">
          <div className="list-main">{t("invitedAs", { by: i.invitedBy, academy: i.academyName, role: t(`role_${i.role}` as Key) })}</div>
          <div className="list-side">
          <Button
            kind="primary"
            disabled={busy || !data.canAccept}
            onClick={() =>
              run(async () => {
                const id = await answer({ inviteId: i._id, accept: true });
                if (id) navigate(`/a/${id}`);
              })
            }
          >
            {t("accept")}
          </Button>
          <Button disabled={busy} onClick={() => run(() => answer({ inviteId: i._id, accept: false }))}>
            {t("decline")}
          </Button>
          </div>
        </div>
      ))}
      {error && <div className="error">{error}</div>}
    </Card>
  );
}

function CreateAcademy({ onClose }: { onClose: () => void }) {
  const { t } = useI18n();
  const sports = useQuery(api.academies.sports) ?? [];
  const create = useMutation(api.academies.create);
  const navigate = useNavigate();
  const [name, setName] = useState("");
  const [sport, setSport] = useState("football");
  const [country, setCountry] = useState(browserCountry);
  const [prefix, setPrefix] = useState("");
  const [prefixTouched, setPrefixTouched] = useState(false);
  const suggested = useQuery(api.academies.prefixFor, { name: name || "Academy" });
  const shownPrefix = prefixTouched ? prefix : (suggested ?? "");
  const { busy, error, run } = useAction();

  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      const id: Id<"academies"> = await create({ name, sport, country, regPrefix: shownPrefix || undefined });
      onClose();
      navigate(`/a/${id}`);
    });
  };

  return (
    <Modal title={t("newAcademy")} onClose={onClose}>
      <form onSubmit={submit} className="stack">
        <Field label={t("academyName")}>
          <input autoFocus value={name} onChange={(e) => setName(e.target.value)} required minLength={2} maxLength={80} />
        </Field>
        <Field label={t("sport")}>
          <select value={sport} onChange={(e) => setSport(e.target.value)}>
            {sports.map((s) => (
              <option key={s} value={s}>
                {t(`sport_${s}` as Key)}
              </option>
            ))}
          </select>
        </Field>
        <Field label={t("country")} hint={t("countryHint")}>
          <CountrySelect value={country} onChange={setCountry} required />
        </Field>
        <Field label={t("regPrefix")} hint={t("regPrefixHint", { example: `${shownPrefix || "FA"}-0001` })}>
          <input
            dir="ltr"
            value={shownPrefix}
            onChange={(e) => {
              setPrefixTouched(true);
              setPrefix(e.target.value.toUpperCase().replace(/[^A-Z]/g, "").slice(0, 4));
            }}
            pattern="[A-Z]{2,4}"
          />
        </Field>
        {error && <div className="error">{error}</div>}
        <div className="row end">
          <Button type="button" onClick={onClose}>
            {t("cancel")}
          </Button>
          <Button kind="primary" type="submit" disabled={busy}>
            {busy ? t("working") : t("create")}
          </Button>
        </div>
      </form>
    </Modal>
  );
}
