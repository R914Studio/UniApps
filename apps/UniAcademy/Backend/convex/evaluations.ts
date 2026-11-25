// Player evaluations: on a date, a coach picks one of the academy's
// evaluation templates and scores each of its items from 1 to 10, with notes.
// Evaluations belong to the academy's registration of the player (each
// academy evaluates for itself).
import { v } from "convex/values";
import { mutation, query, type MutationCtx } from "./_generated/server";
import type { Doc, Id } from "./_generated/dataModel";
import { CAN, fail, requireAccess, type Role } from "./model";
import { getRegistration } from "./players";

const vCriterion = v.object({ name: v.string(), score: v.number() });

/** The scores must be for exactly these items (any order), one each. */
function sameItems(criteria: { name: string; score: number }[], items: string[]) {
  const given = criteria.map((c) => c.name.trim().toLowerCase()).sort();
  const wanted = items.map((i) => i.toLowerCase()).sort();
  if (given.length !== wanted.length || given.some((g, i) => g !== wanted[i])) {
    fail("ITEMS_FIXED", "Score exactly the template's items.");
  }
  // In the template's order.
  return items.map((name) => ({ name, score: criteria.find((c) => c.name.trim().toLowerCase() === name.toLowerCase())!.score }));
}

function clean(date: string, criteria: { name: string; score: number }[], notes: string | undefined, template?: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date) || Number.isNaN(new Date(`${date}T00:00:00Z`).getTime())) fail("BAD_DATE", "Enter a valid date.");
  const out: { name: string; score: number }[] = [];
  const seen = new Set<string>();
  for (const c of criteria) {
    const name = c.name.trim().replace(/\s+/g, " ");
    if (!name) continue;
    if (name.length > 40) fail("TOO_LONG", "That's too long.");
    if (!Number.isInteger(c.score) || c.score < 1 || c.score > 10) fail("BAD_SCORE", "Scores go from 1 to 10.");
    const key = name.toLowerCase();
    if (seen.has(key)) fail("DUPLICATE_CRITERION", "Each item can only be scored once.");
    seen.add(key);
    out.push({ name, score: c.score });
  }
  if (out.length === 0) fail("NO_CRITERIA", "Add at least one thing to evaluate.");
  if (out.length > 30) fail("TOO_MANY_CRITERIA", "Up to 30 items.");
  const n = (notes ?? "").trim();
  if (n.length > 2000) fail("TOO_LONG", "That's too long.");
  const tpl = (template ?? "").trim().slice(0, 60);
  return { date, criteria: out, notes: n === "" ? undefined : n, template: tpl === "" ? undefined : tpl };
}

/** The author, or the owner / an admin, may change or delete an evaluation. */
async function editable(ctx: MutationCtx, evaluationId: Id<"evaluations">) {
  const ev = await ctx.db.get(evaluationId);
  if (!ev) fail("NOT_FOUND", "This evaluation doesn't exist.");
  const { access } = await getRegistration(ctx, ev.registrationId, CAN.evaluate);
  const isAuthor = ev.by === access.user._id;
  if (!isAuthor && !["owner", "admin"].includes(access.membership.role)) fail("FORBIDDEN", "Only its author, the owner or an admin can change it.");
  return ev;
}

export const list = query({
  args: { registrationId: v.id("registrations") },
  handler: async (ctx, { registrationId }) => {
    const { access } = await getRegistration(ctx, registrationId);
    const rows = await ctx.db.query("evaluations").withIndex("by_registration", (q) => q.eq("registrationId", registrationId)).collect();
    rows.sort((a, b) => b.date.localeCompare(a.date) || b.createdAt - a.createdAt);
    const canEvaluate = (CAN.evaluate as readonly Role[]).includes(access.membership.role);
    const manager = ["owner", "admin"].includes(access.membership.role);
    const names = new Map<Id<"users">, string>();
    const out = [];
    for (const e of rows) {
      if (!names.has(e.by)) {
        const u = await ctx.db.get(e.by);
        names.set(e.by, u?.name || u?.email || "");
      }
      out.push({ ...e, byName: names.get(e.by)!, canChange: canEvaluate && (manager || e.by === access.user._id) });
    }
    return { evaluations: out, canEvaluate };
  },
});

export const add = mutation({
  args: { registrationId: v.id("registrations"), templateId: v.id("evalTemplates"), date: v.string(), criteria: v.array(vCriterion), notes: v.optional(v.string()) },
  handler: async (ctx, { registrationId, templateId, date, criteria, notes }) => {
    const { reg, access } = await getRegistration(ctx, registrationId, CAN.evaluate);
    const template = await ctx.db.get(templateId);
    if (!template || template.academyId !== reg.academyId) fail("NO_TEMPLATE", "Pick one of the academy's evaluation templates.");
    const now = Date.now();
    return await ctx.db.insert("evaluations", {
      academyId: reg.academyId,
      registrationId,
      ...clean(date, sameItems(criteria, template.items), notes, template.name),
      by: access.user._id,
      createdAt: now,
      updatedAt: now,
    });
  },
});

/** Changes the date, scores and notes; the items stay those it was made with. */
export const update = mutation({
  args: { evaluationId: v.id("evaluations"), date: v.string(), criteria: v.array(vCriterion), notes: v.optional(v.string()) },
  handler: async (ctx, { evaluationId, date, criteria, notes }) => {
    const ev = await editable(ctx, evaluationId);
    const scores = sameItems(criteria, ev.criteria.map((c) => c.name));
    await ctx.db.patch(evaluationId, { ...clean(date, scores, notes, ev.template), updatedAt: Date.now() });
  },
});

export const remove = mutation({
  args: { evaluationId: v.id("evaluations") },
  handler: async (ctx, { evaluationId }) => {
    await editable(ctx, evaluationId);
    await ctx.db.delete(evaluationId);
  },
});

/** Items this academy's coaches have evaluated before, most used first. */
export const criteriaNames = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    await requireAccess(ctx, academyId, CAN.evaluate);
    const counts = new Map<string, number>();
    const rows: Doc<"evaluations">[] = await ctx.db.query("evaluations").withIndex("by_academy", (q) => q.eq("academyId", academyId)).order("desc").take(300);
    for (const e of rows) for (const c of e.criteria) counts.set(c.name, (counts.get(c.name) ?? 0) + 1);
    return [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 40).map(([name]) => name);
  },
});
