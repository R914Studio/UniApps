// Evaluation templates: an academy's lists of things to evaluate ("Monthly
// fitness test": Speed, Agility, Stamina…). The owner and admins manage them
// in Settings; every evaluation is made from one (a coach picks it and scores
// its items).
import { v } from "convex/values";
import { mutation, query, type MutationCtx } from "./_generated/server";
import type { Id } from "./_generated/dataModel";
import { CAN, fail, requireAccess } from "./model";

function clean(name: string, items: string[]) {
  const n = name.trim().replace(/\s+/g, " ");
  if (!n) fail("TEMPLATE_NAME", "Give the template a name.");
  if (n.length > 60) fail("TOO_LONG", "That's too long.");
  const out: string[] = [];
  const seen = new Set<string>();
  for (const raw of items) {
    const item = raw.trim().replace(/\s+/g, " ");
    if (!item) continue;
    if (item.length > 40) fail("TOO_LONG", "That's too long.");
    if (seen.has(item.toLowerCase())) fail("DUPLICATE_CRITERION", "Each item can only be in the template once.");
    seen.add(item.toLowerCase());
    out.push(item);
  }
  if (out.length === 0) fail("NO_CRITERIA", "Add at least one thing to evaluate.");
  if (out.length > 30) fail("TOO_MANY_CRITERIA", "Up to 30 items.");
  return { name: n, items: out };
}

async function nameFree(ctx: MutationCtx, academyId: Id<"academies">, name: string, except?: Id<"evalTemplates">) {
  const all = await ctx.db.query("evalTemplates").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
  if (all.some((t) => t._id !== except && t.name.toLowerCase() === name.toLowerCase())) fail("TEMPLATE_EXISTS", "There's already a template with this name.");
}

/** Only the owner and admins change or delete templates. */
async function editable(ctx: MutationCtx, templateId: Id<"evalTemplates">) {
  const t = await ctx.db.get(templateId);
  if (!t) fail("NOT_FOUND", "This template doesn't exist.");
  await requireAccess(ctx, t.academyId, CAN.manageTemplates);
  return t;
}

export const list = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    const { membership } = await requireAccess(ctx, academyId, CAN.evaluate);
    const manager = (CAN.manageTemplates as readonly string[]).includes(membership.role);
    const rows = await ctx.db.query("evalTemplates").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
    const out = [];
    for (const t of rows.sort((a, b) => a.name.localeCompare(b.name))) {
      const by = await ctx.db.get(t.createdBy);
      out.push({ ...t, byName: by?.name || by?.email || "", canChange: manager });
    }
    return out;
  },
});

export const create = mutation({
  args: { academyId: v.id("academies"), name: v.string(), items: v.array(v.string()) },
  handler: async (ctx, { academyId, name, items }) => {
    const { user } = await requireAccess(ctx, academyId, CAN.manageTemplates);
    const t = clean(name, items);
    await nameFree(ctx, academyId, t.name);
    const now = Date.now();
    return await ctx.db.insert("evalTemplates", { academyId, ...t, createdBy: user._id, createdAt: now, updatedAt: now });
  },
});

export const update = mutation({
  args: { templateId: v.id("evalTemplates"), name: v.string(), items: v.array(v.string()) },
  handler: async (ctx, { templateId, name, items }) => {
    const existing = await editable(ctx, templateId);
    const t = clean(name, items);
    await nameFree(ctx, existing.academyId, t.name, templateId);
    await ctx.db.patch(templateId, { ...t, updatedAt: Date.now() });
  },
});

/** Deletes the template; evaluations made with it keep their scores (and its name). */
export const remove = mutation({
  args: { templateId: v.id("evalTemplates") },
  handler: async (ctx, { templateId }) => {
    await editable(ctx, templateId);
    await ctx.db.delete(templateId);
  },
});
