// Settings → Venues (owner and admins).
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";
import { api } from "../../Backend/convex/_generated/api";
import type { Doc } from "../../Backend/convex/_generated/dataModel";
import { useI18n } from "./i18n";
import { Button, Card, Field, useAction } from "./ui";

type Academy = NonNullable<ReturnType<typeof useQuery<typeof api.academies.get>>>;

type VenueForm = { name: string; address: string; mapUrl: string; notes: string };
const blankVenue: VenueForm = { name: "", address: "", mapUrl: "", notes: "" };

export function VenuesSection({ academy }: { academy: Academy }) {
  const { t } = useI18n();
  const venues = useQuery(api.places.venues, { academyId: academy._id });
  const add = useMutation(api.places.addVenue);
  const update = useMutation(api.places.updateVenue);
  const remove = useMutation(api.places.removeVenue);
  const [form, setForm] = useState<VenueForm | null>(null);
  const [editingId, setEditingId] = useState<Doc<"venues">["_id"] | null>(null);
  const { busy, error, run } = useAction();
  const set = (k: keyof VenueForm) => (e: React.ChangeEvent<HTMLInputElement>) => setForm((f) => (f ? { ...f, [k]: e.target.value } : f));
  const open = (v?: Doc<"venues">) => {
    setEditingId(v?._id ?? null);
    setForm(v ? { name: v.name, address: v.address ?? "", mapUrl: v.mapUrl ?? "", notes: v.notes ?? "" } : blankVenue);
  };
  return (
    <Card title={t("venues")} actions={!form && <Button onClick={() => open()}>+ {t("addVenue")}</Button>}>
      <p className="muted small">{t("venuesHint")}</p>
      {form && (
        <form
          className="stack venue-form"
          onSubmit={(e) => {
            e.preventDefault();
            run(async () => {
              const args = { name: form.name, address: form.address, mapUrl: form.mapUrl, notes: form.notes };
              if (editingId) await update({ venueId: editingId, ...args });
              else await add({ academyId: academy._id, ...args });
              setForm(null);
            });
          }}
        >
          <div className="grid2">
            <Field label={t("venueName")}>
              <input value={form.name} onChange={set("name")} required maxLength={80} dir="auto" autoFocus />
            </Field>
            <Field label={t("address")}>
              <input value={form.address} onChange={set("address")} maxLength={300} dir="auto" />
            </Field>
            <Field label={t("mapLink")}>
              <input value={form.mapUrl} onChange={set("mapUrl")} dir="ltr" placeholder="https://maps.google.com/…" />
            </Field>
            <Field label={t("notes")}>
              <input value={form.notes} onChange={set("notes")} maxLength={500} dir="auto" />
            </Field>
          </div>
          <div className="row end">
            <Button type="button" onClick={() => setForm(null)}>
              {t("cancel")}
            </Button>
            <Button kind="primary" disabled={busy}>
              {t("save")}
            </Button>
          </div>
        </form>
      )}
      {(venues ?? []).map((v) => (
        <div key={v._id} className="list-row">
          <div className="list-main">
            <strong dir="auto">{v.name}</strong>
            {v.address && (
              <div className="muted small" dir="auto">
                {v.address}
              </div>
            )}
            {v.notes && (
              <div className="muted small" dir="auto">
                {v.notes}
              </div>
            )}
          </div>
          <div className="list-side">
            {v.mapUrl && (
              <a className="link" href={v.mapUrl} target="_blank" rel="noreferrer">
                {t("map")}
              </a>
            )}
            <Button kind="ghost" onClick={() => open(v)}>
              {t("edit")}
            </Button>
            <Button kind="ghost" onClick={() => confirm(t("deleteVenueConfirm", { name: v.name })) && run(() => remove({ venueId: v._id }))}>
              {t("delete")}
            </Button>
          </div>
        </div>
      ))}
      {venues && venues.length === 0 && !form && <p className="muted">{t("noVenues")}</p>}
      {error && <div className="error">{error}</div>}
    </Card>
  );
}
