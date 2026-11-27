// The academy's evaluation templates, in Settings: the owner and admins
// create, change and delete the lists of things to evaluate. Every
// evaluation is made from one of them.
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";
import { api } from "../../Backend/convex/_generated/api";
import type { Doc } from "../../Backend/convex/_generated/dataModel";
import { useI18n } from "./i18n";
import { evalSuggestions } from "./sports";
import { Button, Card, Field, useAction, useNoEnterSubmitFromLists } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;
type Template = Doc<"evalTemplates"> & { byName: string; canChange: boolean };

export function EvalTemplates({ academy }: { academy: Academy }) {
  const { t } = useI18n();
  const templates = useQuery(api.evalTemplates.list, { academyId: academy._id }) as Template[] | undefined;
  const remove = useMutation(api.evalTemplates.remove);
  const [editing, setEditing] = useState<Template | "new" | null>(null);
  const { error, run } = useAction();

  return (
    <div className="card stack" id="templates">
      <div className="row wrap">
        <h2 className="grow settings-title">{t("evalTemplates")}</h2>
        {!editing && (
          <Button kind="primary" onClick={() => setEditing("new")}>
            + {t("newTemplate")}
          </Button>
        )}
      </div>
      <p className="muted">{t("templatesHint")}</p>
      {editing && <TemplateForm academy={academy} editing={editing === "new" ? null : editing} onDone={() => setEditing(null)} />}
      {templates === undefined ? (
        <div className="muted">…</div>
      ) : templates.length === 0 && !editing ? (
        <Card>
          <p className="muted">{t("noTemplates")}</p>
        </Card>
      ) : (
        <div className="template-grid">
          {templates.map((tpl) => (
            <Card key={tpl._id} title={tpl.name} className="template-card">
              <div className="row wrap template-items">
                {tpl.items.map((i) => (
                  <span key={i} className="badge" dir="auto">
                    {i}
                  </span>
                ))}
              </div>
              <div className="row wrap template-foot">
                <span className="muted small grow">
                  {t("itemsN", { n: String(tpl.items.length) })} · {tpl.byName}
                </span>
                {tpl.canChange && (
                  <>
                    <Button kind="ghost" onClick={() => setEditing(tpl)}>
                      {t("edit")}
                    </Button>
                    <Button kind="ghost" onClick={() => confirm(t("deleteTemplateConfirm", { name: tpl.name })) && run(() => remove({ templateId: tpl._id }))}>
                      {t("delete")}
                    </Button>
                  </>
                )}
              </div>
            </Card>
          ))}
        </div>
      )}
      {error && <div className="error">{error}</div>}
    </div>
  );
}

function TemplateForm({ academy, editing, onDone }: { academy: Academy; editing: Template | null; onDone: () => void }) {
  const { t, lang } = useI18n();
  const create = useMutation(api.evalTemplates.create);
  const update = useMutation(api.evalTemplates.update);
  const used = useQuery(api.evaluations.criteriaNames, { academyId: academy._id }) ?? [];
  const [name, setName] = useState(editing?.name ?? "");
  const [items, setItems] = useState<string[]>(editing?.items.length ? [...editing.items] : [""]);
  const { busy, error, run } = useAction();
  const lists = useNoEnterSubmitFromLists();
  const taken = new Set(items.map((i) => i.trim().toLowerCase()));
  const suggestions = [...new Set([...used, ...evalSuggestions(academy.sport).map((s) => s[lang])])];
  const chips = suggestions.filter((s) => !taken.has(s.toLowerCase())).slice(0, 16);
  const addItem = (value = "") =>
    setItems((old) => {
      const empty = old.findIndex((i) => !i.trim());
      if (value && empty >= 0) return old.map((x, j) => (j === empty ? value : x));
      return [...old, value];
    });

  return (
    <form
      onKeyDown={lists.onKeyDown}
      onSubmit={(e) => {
        e.preventDefault();
        if (lists.skip()) return;
        run(async () => {
          if (editing) await update({ templateId: editing._id, name, items });
          else await create({ academyId: academy._id, name, items });
          onDone();
        });
      }}
    >
      <Card title={editing ? t("editTemplate") : t("newTemplate")}>
        <div className="stack">
          <Field label={t("templateName")}>
            <input value={name} onChange={(e) => setName(e.target.value)} required maxLength={60} dir="auto" placeholder={t("templateNameExample")} autoFocus />
          </Field>
          <div className="field-label">{t("templateItems")}</div>
          <div className="eval-edit">
            {items.map((item, i) => (
              <div key={i} className="template-edit-row">
                <span className="template-n">{i + 1}</span>
                <input
                  value={item}
                  onChange={(e) => setItems((old) => old.map((x, j) => (j === i ? e.target.value : x)))}
                  placeholder={t("evaluationItem")}
                  list="template-names"
                  dir="auto"
                  maxLength={40}
                />
                <button type="button" className="eval-remove" aria-label={t("remove")} onClick={() => setItems((old) => old.filter((_, j) => j !== i))}>
                  ✕
                </button>
              </div>
            ))}
            <datalist id="template-names">
              {suggestions.map((s) => (
                <option key={s} value={s} />
              ))}
            </datalist>
          </div>
          {items.length < 30 && (
            <div className="row">
              <Button type="button" onClick={() => addItem()}>
                + {t("addItem")}
              </Button>
            </div>
          )}
          {chips.length > 0 && (
            <div>
              <div className="field-label">{t("quickAdd")}</div>
              <div className="row wrap eval-chips">
                {chips.map((c) => (
                  <button type="button" key={c} className="chip" onClick={() => addItem(c)}>
                    + {c}
                  </button>
                ))}
              </div>
            </div>
          )}
          {error && <div className="error">{error}</div>}
          <div className="row end">
            <Button type="button" onClick={onDone}>
              {t("cancel")}
            </Button>
            <Button type="submit" kind="primary" disabled={busy}>
              {busy ? t("working") : t("save")}
            </Button>
          </div>
        </div>
      </Card>
    </form>
  );
}
