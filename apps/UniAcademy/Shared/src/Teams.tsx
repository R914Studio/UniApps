// The Teams section: the academy's teams (a coach sees only theirs), a team's
// page with its players, making and changing a team, and putting players in
// it. Teams are labels: deleting one never deletes players (spec §6).
import { useMutation, useQuery } from "convex/react";
import { useMemo, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Doc, Id } from "../../Backend/convex/_generated/dataModel";
import { useI18n } from "./i18n";
import { Avatar } from "./Players";
import { Button, Card, ConfirmDialog, Field, Modal, textOn, useAction } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;
const MANAGERS = ["owner", "admin", "registrar"];
/** A team's short badge: "U12 A" → U12, "Falcons Elite" → FE. */
export function teamBadge(name: string): string {
  const words = name.trim().split(/\s+/);
  if (words[0].length <= 3) return words[0].toUpperCase();
  return words.slice(0, 2).map((w) => [...w][0]).join("").toUpperCase();
}

const COLORS = ["#1d6b4e", "#2f6fb0", "#b0412f", "#9c7a1e", "#6a3fa0", "#2a8f8f", "#c25a8a", "#4a5a6a"];

export function TeamsList({ academy }: { academy: Academy }) {
  const { t } = useI18n();
  const teams = useQuery(api.teams.list, { academyId: academy._id });
  const [creating, setCreating] = useState(false);
  const canManage = MANAGERS.includes(academy.role);
  return (
    <div className="stack">
      <div className="row wrap">
        <h1 className="grow">{t("teams")}</h1>
        {canManage && (
          <Button kind="primary" onClick={() => setCreating(true)}>
            + {t("newTeam")}
          </Button>
        )}
      </div>
      {teams === undefined ? (
        <div className="muted">…</div>
      ) : teams.length === 0 ? (
        <Card>
          <p className="muted">{academy.role === "coach" ? t("coachNoTeams") : t("noTeams")}</p>
        </Card>
      ) : (
        <div className="team-grid">
          {teams.map((tm) => (
            <Link key={tm._id} to={`/a/${academy._id}/teams/${tm._id}`} className="team-card" style={{ borderTopColor: tm.color }}>
              <div className="team-swatch" style={{ background: tm.color, color: textOn(tm.color) }}>
                {teamBadge(tm.name)}
              </div>
              <div className="list-main">
                <div className="player-name">{tm.name}</div>
                <div className="muted small">
                  {t("playerCount", { n: String(tm.players) })}
                </div>
                <div className="muted small ellipsis">{tm.coaches.length ? `${t("coachesLabel")}: ${tm.coaches.join("، ")}` : t("noCoach")}</div>
              </div>
            </Link>
          ))}
        </div>
      )}
      {creating && <TeamForm academy={academy} onClose={() => setCreating(false)} />}
    </div>
  );
}

export function TeamPage({ academy, teamId }: { academy: Academy; teamId: Id<"teams"> }) {
  const { t, lang } = useI18n();
  const navigate = useNavigate();
  const data = useQuery(api.teams.get, { teamId });
  const removePlayer = useMutation(api.teams.removePlayer);
  const removeTeam = useMutation(api.teams.remove);
  const [editing, setEditing] = useState(false);
  const [adding, setAdding] = useState(false);
  // The player whose ✕ was clicked, waiting for "are you sure?".
  const [removing, setRemoving] = useState<{ _id: Id<"registrations">; firstName: string; lastName: string } | null>(null);
  const { busy, error, run } = useAction();
  if (data === undefined) return <div className="muted">…</div>;
  const { team, players, coaches } = data;
  const age = (birth: string) => {
    const [y, m, d] = birth.split("-").map(Number);
    const now = new Date();
    return now.getFullYear() - y - (now.getMonth() + 1 < m || (now.getMonth() + 1 === m && now.getDate() < d) ? 1 : 0);
  };
  return (
    <div className="stack">
      <Link to={`/a/${academy._id}/teams`} className="link">
        {lang === "ar" ? "›" : "‹"} {t("teams")}
      </Link>
      <Card className="team-head" >
        <div className="row wrap">
          <div className="team-swatch big" style={{ background: team.color, color: textOn(team.color) }}>
            {teamBadge(team.name)}
          </div>
          <div className="list-main">
            <h1>{team.name}</h1>
            <div className="row wrap profile-tags">
              <span className="badge">{t("playerCount", { n: String(players.length) })}</span>
              <span className="muted small">{coaches.length ? `${t("coachesLabel")}: ${coaches.map((c) => c.name).join("، ")}` : t("noCoach")}</span>
            </div>
          </div>
        </div>
        {data.canEdit && (
          <div className="row wrap profile-actions">
            <Button kind="primary" onClick={() => setAdding(true)}>
              + {t("addPlayers")}
            </Button>
            <Button onClick={() => setEditing(true)}>{t("edit")}</Button>
            <Button
              kind="ghost"
              disabled={busy}
              onClick={() =>
                confirm(t("deleteTeamConfirm", { name: team.name })) &&
                run(async () => {
                  await removeTeam({ teamId });
                  navigate(`/a/${academy._id}/teams`);
                })
              }
            >
              {t("delete")}
            </Button>
          </div>
        )}
        {error && <div className="error">{error}</div>}
      </Card>
      {players.length === 0 ? (
        <Card>
          <p className="muted">{t("teamEmpty")}</p>
        </Card>
      ) : (
        <div className="player-grid">
          {players.map((p) => (
            <div key={p._id} className="player-card">
              <Link to={`/a/${academy._id}/players/${p._id}`} className="player-link">
                <Avatar url={p.thumbUrl} name={p.firstName} size={52} />
                <div className="list-main">
                  <div className="player-name">
                    {p.firstName} {p.lastName}
                  </div>
                  <div className="muted small">
                    <bdi dir="ltr">{p.regNumber}</bdi> · {t("ageYears", { n: String(age(p.birthDate)) })}
                    {p.position && ` · ${p.position}`}
                  </div>
                </div>
              </Link>
              {p.jersey !== undefined && <div className="jersey">{p.jersey}</div>}
              {data.canEdit && (
                <button
                  type="button"
                  className="eval-remove"
                  title={t("removeFromTeam")}
                  aria-label={t("removeFromTeam")}
                  onClick={() => setRemoving(p)}
                >
                  ✕
                </button>
              )}
            </div>
          ))}
        </div>
      )}
      {editing && <TeamForm academy={academy} team={team} onClose={() => setEditing(false)} />}
      {removing && (
        <ConfirmDialog
          title={t("removeFromTeamTitle")}
          message={
            <>
              {t("removeFromTeamConfirm", { name: `${removing.firstName} ${removing.lastName}`, team: team.name })}
              <span className="muted small">{t("removeFromTeamNote")}</span>
            </>
          }
          action={t("removeFromTeam")}
          danger
          busy={busy}
          onConfirm={() =>
            run(async () => {
              await removePlayer({ teamId, registrationId: removing._id });
              setRemoving(null);
            })
          }
          onClose={() => setRemoving(null)}
        />
      )}
      {adding && <AddPlayers academy={academy} team={team} inTeam={players.map((p) => p._id)} onClose={() => setAdding(false)} />}
    </div>
  );
}

function TeamForm({ academy, team, onClose }: { academy: Academy; team?: Doc<"teams">; onClose: () => void }) {
  const { t } = useI18n();
  const navigate = useNavigate();
  const create = useMutation(api.teams.create);
  const update = useMutation(api.teams.update);
  const staff = useQuery(api.staff.list, { academyId: academy._id });
  const [name, setName] = useState(team?.name ?? "");
  const [color, setColor] = useState(team?.color ?? COLORS[0]);
  const [coachIds, setCoachIds] = useState<Id<"users">[]>(team?.coachIds ?? []);
  const { busy, error, run } = useAction();
  const coaches = (staff?.members ?? []).filter((m) => ["coach", "admin", "owner"].includes(m.role));
  const toggle = (id: Id<"users">) => setCoachIds((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));

  return (
    <Modal title={team ? t("editTeam") : t("newTeam")} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          run(async () => {
            const args = { name, color, coachIds };
            if (team) await update({ teamId: team._id, ...args });
            else navigate(`/a/${academy._id}/teams/${await create({ academyId: academy._id, ...args })}`);
            onClose();
          });
        }}
      >
        <Field label={t("teamName")}>
          <input value={name} onChange={(e) => setName(e.target.value)} required maxLength={60} dir="auto" autoFocus placeholder={t("teamNameExample")} />
        </Field>
        <div className="field">
          <span className="field-label">{t("colour")}</span>
          <div className="row wrap">
            {COLORS.map((c) => (
              <button type="button" key={c} className={`swatch-pick ${color === c ? "on" : ""}`} style={{ background: c }} onClick={() => setColor(c)} aria-label={c} />
            ))}
            <input type="color" value={color} onChange={(e) => setColor(e.target.value)} aria-label={t("colour")} />
          </div>
        </div>
        <div className="field">
          <span className="field-label">{t("coachesLabel")}</span>
          {coaches.length === 0 ? (
            <span className="field-hint">{t("noCoachesHint")}</span>
          ) : (
            <div className="check-list">
              {coaches.map((m) => (
                <label key={m.userId} className="check-row">
                  <input type="checkbox" checked={coachIds.includes(m.userId)} onChange={() => toggle(m.userId)} />
                  <span className="grow">{m.name || m.email}</span>
                  <span className="muted small">{t(`role_${m.role}`)}</span>
                </label>
              ))}
            </div>
          )}
        </div>
        {error && <div className="error">{error}</div>}
        <div className="row end">
          <Button type="button" onClick={onClose}>
            {t("cancel")}
          </Button>
          <Button type="submit" kind="primary" disabled={busy}>
            {busy ? t("working") : team ? t("save") : t("create")}
          </Button>
        </div>
      </form>
    </Modal>
  );
}

/** Pick players to put in the team: search, filter by birth year, tick. */
function AddPlayers({ academy, team, inTeam, onClose }: { academy: Academy; team: Doc<"teams">; inTeam: Id<"registrations">[]; onClose: () => void }) {
  const { t } = useI18n();
  const players = useQuery(api.players.list, { academyId: academy._id, archived: false });
  const add = useMutation(api.teams.addPlayers);
  const [q, setQ] = useState("");
  const [born, setBorn] = useState("");
  const years = useMemo(() => [...new Set((players ?? []).map((p) => p.birthDate.slice(0, 4)))].sort().reverse(), [players]);
  const [picked, setPicked] = useState<Id<"registrations">[]>([]);
  const { busy, error, run } = useAction();
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return (players ?? []).filter(
      (p) =>
        !inTeam.includes(p._id) &&
        (!born || p.birthDate.startsWith(born)) &&
        (!needle || `${p.firstName} ${p.lastName} ${p.otherName} ${p.regNumber}`.toLowerCase().includes(needle)),
    );
  }, [players, q, born, inTeam]);
  const toggle = (id: Id<"registrations">) => setPicked((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));

  return (
    <Modal title={t("addPlayersTo", { team: team.name })} onClose={onClose}>
      <div className="row wrap">
        <input type="search" className="grow" placeholder={t("searchPlayers")} value={q} onChange={(e) => setQ(e.target.value)} autoFocus />
        {years.length > 1 && (
          <select value={born} onChange={(e) => setBorn(e.target.value)} aria-label={t("bornIn")}>
            <option value="">{t("allYears")}</option>
            {years.map((y) => (
              <option key={y} value={y}>
                {t("bornInYear", { year: y })}
              </option>
            ))}
          </select>
        )}
      </div>
      <div className="pick-list">
        {players === undefined ? (
          <div className="muted">…</div>
        ) : shown.length === 0 ? (
          <div className="muted">{t("noMatches")}</div>
        ) : (
          shown.map((p) => (
            <label key={p._id} className="check-row">
              <input type="checkbox" checked={picked.includes(p._id)} onChange={() => toggle(p._id)} />
              <Avatar url={p.thumbUrl} name={p.firstName} size={36} />
              <span className="grow">
                {p.firstName} {p.lastName}
                <span className="muted small">
                  {" "}
                  · <bdi dir="ltr">{p.regNumber}</bdi> · {t("ageYears", { n: String(p.age) })}
                </span>
              </span>
            </label>
          ))
        )}
      </div>
      {error && <div className="error">{error}</div>}
      <div className="row end">
        <Button type="button" onClick={onClose}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={busy || picked.length === 0}
          onClick={() =>
            run(async () => {
              await add({ teamId: team._id, registrationIds: picked });
              onClose();
            })
          }
        >
          {t("addN", { n: String(picked.length) })}
        </Button>
      </div>
    </Modal>
  );
}

/** From the players list (⋮ → Add to team): a pop-up to tick the player's teams. */
export function PlayerTeamsDialog({
  academy,
  player,
  onClose,
}: {
  academy: Academy;
  player: { _id: Id<"registrations">; firstName: string; lastName: string; teamIds: Id<"teams">[] };
  onClose: () => void;
}) {
  const { t } = useI18n();
  const all = useQuery(api.teams.list, { academyId: academy._id });
  const setTeams = useMutation(api.teams.setPlayerTeams);
  const [picked, setPicked] = useState<Id<"teams">[]>(player.teamIds);
  const { busy, error, run } = useAction();
  const changed = picked.length !== player.teamIds.length || picked.some((id) => !player.teamIds.includes(id));
  return (
    <Modal title={t("teamsOf", { name: `${player.firstName} ${player.lastName}` })} onClose={onClose}>
      {all === undefined ? (
        <p className="muted">…</p>
      ) : all.length === 0 ? (
        <div className="stack">
          <p className="muted">{t("noTeams")}</p>
          <div className="row end">
            <Link to={`/a/${academy._id}/teams`} className="btn btn-primary">
              {t("goToTeams")}
            </Link>
          </div>
        </div>
      ) : (
        <div className="check-list">
          {all.map((tm) => (
            <label key={tm._id} className="check-row">
              <input type="checkbox" checked={picked.includes(tm._id)} onChange={() => setPicked((c) => (c.includes(tm._id) ? c.filter((x) => x !== tm._id) : [...c, tm._id]))} />
              <span className="dot" style={{ background: tm.color }} />
              <span className="grow">{tm.name}</span>
            </label>
          ))}
        </div>
      )}
      {error && <div className="error">{error}</div>}
      {all && all.length > 0 && (
        <div className="row end">
          <Button type="button" onClick={onClose}>
            {t("cancel")}
          </Button>
          <Button
            type="button"
            kind="primary"
            disabled={busy || !changed}
            onClick={() =>
              run(async () => {
                await setTeams({ registrationId: player._id, teamIds: picked });
                onClose();
              })
            }
          >
            {busy ? t("working") : t("save")}
          </Button>
        </div>
      )}
    </Modal>
  );
}

/** On a player's profile: their teams, and (for managers) choosing them. */
export function PlayerTeams({ academy, registrationId }: { academy: Academy; registrationId: Id<"registrations"> }) {
  const { t } = useI18n();
  const mine = useQuery(api.teams.ofPlayer, { registrationId });
  const all = useQuery(api.teams.list, MANAGERS.includes(academy.role) ? { academyId: academy._id } : "skip");
  const setTeams = useMutation(api.teams.setPlayerTeams);
  const [editing, setEditing] = useState(false);
  const [picked, setPicked] = useState<Id<"teams">[]>([]);
  const { busy, error, run } = useAction();
  if (!mine) return null;
  return (
    <Card
      title={t("teams")}
      actions={
        all &&
        !editing && (
          <Button
            kind="ghost"
            onClick={() => {
              setPicked(mine.map((x) => x._id));
              setEditing(true);
            }}
          >
            {t("edit")}
          </Button>
        )
      }
    >
      {editing && all ? (
        <div className="stack">
          {all.length === 0 ? (
            <p className="muted">{t("noTeams")}</p>
          ) : (
            <div className="check-list">
              {all.map((tm) => (
                <label key={tm._id} className="check-row">
                  <input type="checkbox" checked={picked.includes(tm._id)} onChange={() => setPicked((c) => (c.includes(tm._id) ? c.filter((x) => x !== tm._id) : [...c, tm._id]))} />
                  <span className="dot" style={{ background: tm.color }} />
                  <span className="grow">{tm.name}</span>
                </label>
              ))}
            </div>
          )}
          {error && <div className="error">{error}</div>}
          <div className="row end">
            <Button onClick={() => setEditing(false)}>{t("cancel")}</Button>
            <Button kind="primary" disabled={busy} onClick={() => run(async () => { await setTeams({ registrationId, teamIds: picked }); setEditing(false); })}>
              {t("save")}
            </Button>
          </div>
        </div>
      ) : mine.length === 0 ? (
        <p className="muted">{t("notInTeams")}</p>
      ) : (
        <div className="row wrap">
          {mine.map((tm) => (
            <Link key={tm._id} to={`/a/${academy._id}/teams/${tm._id}`} className="team-chip" style={{ background: tm.color, color: textOn(tm.color) }}>
              {tm.name}
            </Link>
          ))}
        </div>
      )}
    </Card>
  );
}
