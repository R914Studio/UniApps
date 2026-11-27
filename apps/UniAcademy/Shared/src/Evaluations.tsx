// A player's evaluations, on their profile: the latest one as bars (with the
// change since the one before), the history, and adding / changing one. An
// evaluation is always made from one of the academy's templates (Settings →
// Evaluation templates): the coach picks it and scores each item 1 to 10.
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";
import { Link } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Doc, Id } from "../../Backend/convex/_generated/dataModel";
import { useI18n } from "./i18n";
import { Button, Card, Field, Modal, useAction } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;
type Evaluation = Doc<"evaluations"> & { byName: string; canChange: boolean };
type Row = { name: string; score: number };

const today = () => new Date().toLocaleDateString("en-CA");

export function Evaluations({ academy, registrationId }: { academy: Academy; registrationId: Id<"registrations"> }) {
  const { t, date } = useI18n();
  const data = useQuery(api.evaluations.list, { registrationId });
  const remove = useMutation(api.evaluations.remove);
  const templates = useQuery(api.evalTemplates.list, data?.canEvaluate ? { academyId: academy._id } : "skip");
  const [editing, setEditing] = useState<Evaluation | "new" | null>(null);
  const [noTemplates, setNoTemplates] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const { error, run } = useAction();
  if (!data) return null;
  const startNew = () => {
    if (templates && templates.length === 0) setNoTemplates(true);
    else setEditing("new");
  };
  const list = data.evaluations as Evaluation[];
  const [latest, previous] = list;
  const fmt = (d: string) => date(new Date(`${d}T00:00:00`).getTime());

  if (editing) {
    return (
      <EvaluationForm
        academy={academy}
        registrationId={registrationId}
        editing={editing === "new" ? null : editing}
        latest={latest}
        templates={templates ?? []}
        onDone={() => setEditing(null)}
      />
    );
  }

  return (
    <Card
      title={t("evaluations")}
      actions={
        data.canEvaluate && (
          <Button kind="primary" onClick={startNew} disabled={templates === undefined}>
            + {t("addEvaluation")}
          </Button>
        )
      }
    >
      {noTemplates && (
        <div className="notice" role="alert">
          <strong>{t("noTemplatesTitle")}</strong>
          <p>{["owner", "admin"].includes(academy.role) ? t("noTemplatesManager") : t("noTemplatesCoach")}</p>
          <div className="row wrap">
            {["owner", "admin"].includes(academy.role) && (
              <Link to={`/a/${academy._id}/settings#templates`} className="btn btn-primary">
                {t("goToTemplates")}
              </Link>
            )}
            <Button onClick={() => setNoTemplates(false)}>{t("close")}</Button>
          </div>
        </div>
      )}
      {!latest ? (
        <p className="muted">{data.canEvaluate ? t("noEvaluationsYet") : t("noEvaluations")}</p>
      ) : (
        <>
          <div className="eval-head">
            <strong>{t("latestEvaluation")}</strong>
            <span className="muted small">
              {fmt(latest.date)} · {latest.byName}
            </span>
            {latest.template && <span className="badge" dir="auto">{latest.template}</span>}
            <span className="grow" />
            <Score value={average(latest)} big />
          </div>
          <Bars evaluation={latest} previous={previous} />
          {latest.notes && <p className="eval-notes">{latest.notes}</p>}
          {latest.canChange && (
            <div className="row">
              <Button kind="ghost" onClick={() => setEditing(latest)}>
                {t("edit")}
              </Button>
            </div>
          )}

          {list.length > 1 && (
            <>
              <h3>{t("evaluationHistory")}</h3>
              {list.slice(1).map((e, i) => (
                <div key={e._id} className="eval-row">
                  <button type="button" className="eval-toggle" onClick={() => setOpen(open === e._id ? null : e._id)} aria-expanded={open === e._id}>
                    <span>{fmt(e.date)}</span>
                    <span className="muted small grow ellipsis">
                      {e.template ? `${e.template} · ` : ""}
                      {e.byName} · {t("itemsN", { n: String(e.criteria.length) })}
                    </span>
                    <Score value={average(e)} />
                  </button>
                  {open === e._id && (
                    <div className="eval-detail">
                      <Bars evaluation={e} previous={list[i + 2]} />
                      {e.notes && <p className="eval-notes">{e.notes}</p>}
                      {e.canChange && (
                        <div className="row">
                          <Button kind="ghost" onClick={() => setEditing(e)}>
                            {t("edit")}
                          </Button>
                          <Button kind="ghost" onClick={() => confirm(t("deleteEvaluationConfirm")) && run(() => remove({ evaluationId: e._id }))}>
                            {t("delete")}
                          </Button>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              ))}
            </>
          )}
        </>
      )}
      {error && <div className="error">{error}</div>}
    </Card>
  );
}

function average(e: { criteria: Row[] }): number {
  return e.criteria.reduce((s, c) => s + c.score, 0) / Math.max(1, e.criteria.length);
}

function Score({ value, big }: { value: number; big?: boolean }) {
  return <span className={`score ${big ? "big" : ""} ${tone(value)}`}>{value.toFixed(1).replace(/\.0$/, "")}</span>;
}

function tone(v: number) {
  return v >= 8 ? "good" : v >= 5 ? "mid" : "low";
}

/** One bar per item, with ▲/▼ against the same item in `previous`. */
function Bars({ evaluation, previous }: { evaluation: { criteria: Row[] }; previous?: { criteria: Row[] } }) {
  const { t } = useI18n();
  return (
    <div className="eval-bars">
      {evaluation.criteria.map((c) => {
        const before = previous?.criteria.find((p) => p.name.toLowerCase() === c.name.toLowerCase());
        const diff = before ? c.score - before.score : 0;
        return (
          <div key={c.name} className="eval-bar">
            <span className="eval-name ellipsis" dir="auto">
              {c.name}
            </span>
            <span className="eval-track">
              <span className={`eval-fill ${tone(c.score)}`} style={{ width: `${c.score * 10}%` }} />
            </span>
            <span className="eval-score">{c.score}</span>
            <span className={`eval-diff ${diff > 0 ? "up" : diff < 0 ? "down" : ""}`} title={before ? t("previousScore", { n: String(before.score) }) : undefined}>
              {diff > 0 ? `▲${diff}` : diff < 0 ? `▼${-diff}` : ""}
            </span>
          </div>
        );
      })}
    </div>
  );
}

/**
 * From the players list (⋮ → Evaluate): a new evaluation in a pop-up, the same
 * as Add evaluation on the player's profile.
 */
export function QuickEvaluation({
  academy,
  player,
  onClose,
}: {
  academy: Academy;
  player: { _id: Id<"registrations">; firstName: string; lastName: string };
  onClose: () => void;
}) {
  const { t } = useI18n();
  const data = useQuery(api.evaluations.list, { registrationId: player._id });
  const templates = useQuery(api.evalTemplates.list, { academyId: academy._id });
  const title = t("evaluationOf", { name: `${player.firstName} ${player.lastName}` });
  if (!data || !templates) {
    return (
      <Modal title={title} onClose={onClose}>
        <p className="muted">…</p>
      </Modal>
    );
  }
  if (templates.length === 0) {
    const manager = ["owner", "admin"].includes(academy.role);
    return (
      <Modal title={t("noTemplatesTitle")} onClose={onClose}>
        <p>{manager ? t("noTemplatesManager") : t("noTemplatesCoach")}</p>
        <div className="row end">
          <Button type="button" onClick={onClose}>
            {t("close")}
          </Button>
          {manager && (
            <Link to={`/a/${academy._id}/settings#templates`} className="btn btn-primary">
              {t("goToTemplates")}
            </Link>
          )}
        </div>
      </Modal>
    );
  }
  return (
    <EvaluationForm
      registrationId={player._id}
      editing={null}
      latest={(data.evaluations as Evaluation[])[0]}
      templates={templates}
      onDone={onClose}
      modalTitle={title}
    />
  );
}

function EvaluationForm({
  registrationId,
  editing,
  latest,
  templates,
  onDone,
  modalTitle,
}: {
  academy?: Academy;
  registrationId: Id<"registrations">;
  editing: Evaluation | null;
  latest?: Evaluation;
  templates: Doc<"evalTemplates">[];
  onDone: () => void;
  /** Shown in a pop-up with this title, instead of on the page. */
  modalTitle?: string;
}) {
  const { t } = useI18n();
  const add = useMutation(api.evaluations.add);
  const update = useMutation(api.evaluations.update);
  const [day, setDay] = useState(editing?.date ?? today());
  // A new one uses the template of the last evaluation if it still exists, else the first.
  const startTemplate = templates.find((x) => x.name === latest?.template) ?? templates[0];
  const [templateId, setTemplateId] = useState<Id<"evalTemplates"> | undefined>(editing ? undefined : startTemplate?._id);
  // An item scored last time starts at that score; anything new at 5.
  const lastScore = (name: string) => latest?.criteria.find((c) => c.name.toLowerCase() === name.toLowerCase())?.score ?? 5;
  const fromTemplate = (id: Id<"evalTemplates"> | undefined) =>
    (templates.find((x) => x._id === id)?.items ?? []).map((name) => ({ name, score: lastScore(name) }));
  const [rows, setRows] = useState<Row[]>(editing ? editing.criteria.map((c) => ({ ...c })) : fromTemplate(startTemplate?._id));
  const [notes, setNotes] = useState(editing?.notes ?? "");
  const { busy, error, run } = useAction();
  const pick = (id: Id<"evalTemplates">) => {
    setTemplateId(id);
    setRows(fromTemplate(id));
  };

  const save = (e: React.FormEvent) => {
    e.preventDefault();
    run(async () => {
      if (editing) await update({ evaluationId: editing._id, date: day, criteria: rows, notes });
      else if (templateId) await add({ registrationId, templateId, date: day, criteria: rows, notes });
      onDone();
    });
  };

  const body = (
        <div className="stack">
          <div className="row wrap eval-start">
            <Field label={t("evaluationDate")}>
              <input type="date" value={day} onChange={(e) => setDay(e.target.value)} required className="date-input" />
            </Field>
            {editing ? (
              editing.template && (
                <Field label={t("template")}>
                  <span className="badge template-badge" dir="auto">
                    {editing.template}
                  </span>
                </Field>
              )
            ) : (
              <Field label={t("template")}>
                <select value={templateId} onChange={(e) => pick(e.target.value as Id<"evalTemplates">)} className="template-select" required>
                  {templates.map((x) => (
                    <option key={x._id} value={x._id}>
                      {x.name} ({x.items.length})
                    </option>
                  ))}
                </select>
              </Field>
            )}
          </div>
          <div className="eval-edit">
            {rows.map((r, i) => (
              <div key={r.name} className="eval-score-row">
                <span className="eval-name" dir="auto">
                  {r.name}
                </span>
                <input
                  type="range"
                  min={1}
                  max={10}
                  step={1}
                  value={r.score}
                  onChange={(e) => setRows((old) => old.map((x, j) => (j === i ? { ...x, score: Number(e.target.value) } : x)))}
                  className="eval-slider"
                  aria-label={`${t("score")}: ${r.name}`}
                />
                <span className={`score ${tone(r.score)}`}>{r.score}</span>
              </div>
            ))}
          </div>
          <Field label={t("notes")}>
            <textarea value={notes} onChange={(e) => setNotes(e.target.value)} rows={3} dir="auto" maxLength={2000} />
          </Field>
          {error && <div className="error">{error}</div>}
          <div className="row end">
            <Button type="button" onClick={onDone}>
              {t("cancel")}
            </Button>
            <Button type="submit" kind="primary" disabled={busy || (!editing && !templateId)}>
              {busy ? t("working") : t("save")}
            </Button>
          </div>
        </div>
  );
  if (modalTitle) {
    return (
      <Modal title={modalTitle} onClose={onDone}>
        <form onSubmit={save} className="eval-modal">
          {body}
        </form>
      </Modal>
    );
  }
  return (
    <form onSubmit={save}>
      <Card title={editing ? t("editEvaluation") : t("addEvaluation")}>{body}</Card>
    </form>
  );
}
