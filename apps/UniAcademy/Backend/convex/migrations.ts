// One-off data changes. Run from the Convex dashboard (Functions →
// migrations), then delete this file.
import { internalMutation } from "./_generated/server";

/** Guardians without a WhatsApp number get their phone number as it. */
export const guardianWhatsapp = internalMutation({
  args: {},
  handler: async (ctx) => {
    const changed: string[] = [];
    for (const p of await ctx.db.query("people").collect()) {
      if (!p.guardians.some((g) => !g.whatsapp && g.phone)) continue;
      const guardians = p.guardians.map((g) => (!g.whatsapp && g.phone ? { ...g, whatsapp: g.phone } : g));
      await ctx.db.patch(p._id, { guardians });
      changed.push(`${p.firstName} ${p.lastName}`);
    }
    return { changed: changed.length, players: changed };
  },
});
