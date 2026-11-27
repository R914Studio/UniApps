// Academies: create, list yours, read, edit, delete (owner only).
import { v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { isPlayerColumn } from "./columns";
import { isCountry } from "./phones";
import {
  CAN,
  DEFAULT_COLORS,
  FONT_IDS,
  SPORTS,
  fail,
  isColor,
  isEmail,
  isPrefix,
  normalizeEmail,
  requireAccess,
  requireUser,
  suggestPrefix,
  vColors,
  vLook,
} from "./model";

const MAX_TEXT = 500;

function cleanName(name: string): string {
  const n = name.trim().replace(/\s+/g, " ");
  if (n.length < 2 || n.length > 80) fail("BAD_NAME", "The academy's name must be 2 to 80 characters.");
  return n;
}

function checkSport(sport: string) {
  if (!(SPORTS as readonly string[]).includes(sport)) fail("BAD_SPORT", "Pick a sport from the list.");
}

export const create = mutation({
  args: { name: v.string(), sport: v.string(), country: v.optional(v.string()), regPrefix: v.optional(v.string()) },
  handler: async (ctx, args) => {
    const user = await requireUser(ctx);
    const name = cleanName(args.name);
    checkSport(args.sport);
    if (args.country && !isCountry(args.country)) fail("BAD_COUNTRY", "Pick a country from the list.");
    const regPrefix = (args.regPrefix ?? suggestPrefix(name)).trim().toUpperCase();
    if (!isPrefix(regPrefix)) fail("BAD_PREFIX", "The number prefix must be 2 to 4 letters (A–Z).");
    const now = Date.now();
    const academyId = await ctx.db.insert("academies", {
      name,
      sport: args.sport,
      country: args.country || undefined,
      colors: DEFAULT_COLORS,
      regPrefix,
      nextRegNumber: 1,
      ownerId: user._id,
      createdAt: now,
    });
    await ctx.db.insert("memberships", { academyId, userId: user._id, role: "owner", createdAt: now });
    return academyId;
  },
});

/** The academies you belong to, with your role in each. */
export const mine = query({
  args: {},
  handler: async (ctx) => {
    const user = await requireUser(ctx);
    const memberships = await ctx.db.query("memberships").withIndex("by_user", (q) => q.eq("userId", user._id)).collect();
    const out = [];
    for (const m of memberships) {
      const a = await ctx.db.get(m.academyId);
      if (!a || a.deletedAt !== undefined) continue;
      out.push({
        _id: a._id,
        name: a.name,
        sport: a.sport,
        colors: a.colors,
        font: a.font ?? "",
        logoUrl: a.logo ? await ctx.storage.getUrl(a.logo) : null,
        role: m.role,
      });
    }
    return out.sort((a, b) => a.name.localeCompare(b.name));
  },
});

export const get = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    const { academy, membership } = await requireAccess(ctx, academyId);
    const { nextRegNumber: _next, ...rest } = academy;
    return { ...rest, logoUrl: academy.logo ? await ctx.storage.getUrl(academy.logo) : null, role: membership.role };
  },
});

const optionalText = v.optional(v.string());

/** Which columns the players table shows, in order (columns.ts). */
export const setPlayerColumns = mutation({
  args: { academyId: v.id("academies"), columns: v.union(v.null(), v.array(v.string())) },
  handler: async (ctx, { academyId, columns }) => {
    await requireAccess(ctx, academyId, CAN.editAcademy);
    if (columns === null) return await ctx.db.patch(academyId, { playerColumns: undefined });
    const clean = [...new Set(columns)];
    if (clean.some((c) => !isPlayerColumn(c))) fail("BAD_COLUMN", "That column doesn't exist.");
    await ctx.db.patch(academyId, { playerColumns: clean });
  },
});

export const update = mutation({
  args: {
    academyId: v.id("academies"),
    name: optionalText,
    sport: optionalText,
    description: optionalText,
    founded: optionalText,
    phone: optionalText,
    email: optionalText,
    website: optionalText,
    social: v.optional(v.array(v.string())),
    address: optionalText,
    city: optionalText,
    country: optionalText,
    location: v.optional(v.union(v.null(), v.object({ lat: v.number(), lng: v.number() }))),
    colors: v.optional(vColors),
    theme: v.optional(vLook),
    font: optionalText,
    regPrefix: optionalText,
  },
  handler: async (ctx, { academyId, ...fields }) => {
    const { academy } = await requireAccess(ctx, academyId, CAN.editAcademy);
    // A country from the list (an older one typed as text may stay as it is).
    if (fields.country && !isCountry(fields.country.trim()) && fields.country.trim() !== academy.country) fail("BAD_COUNTRY", "Pick a country from the list.");
    const patch: Record<string, unknown> = {};
    if (fields.name !== undefined) patch.name = cleanName(fields.name);
    if (fields.sport !== undefined) {
      checkSport(fields.sport);
      patch.sport = fields.sport;
    }
    for (const key of ["description", "founded", "phone", "website", "address", "city", "country"] as const) {
      const value = fields[key];
      if (value !== undefined) {
        const t = value.trim();
        if (t.length > MAX_TEXT) fail("TOO_LONG", "That's too long.");
        patch[key] = t === "" ? undefined : t;
      }
    }
    if (fields.email !== undefined) {
      const e = normalizeEmail(fields.email);
      if (e !== "" && !isEmail(e)) fail("BAD_EMAIL", "That email address doesn't look right.");
      patch.email = e === "" ? undefined : e;
    }
    if (fields.social !== undefined) patch.social = fields.social.map((s) => s.trim()).filter(Boolean).slice(0, 10);
    if (fields.location !== undefined) patch.location = fields.location ?? undefined;
    if (fields.colors !== undefined) {
      const { primary, secondary, accent } = fields.colors;
      if (!isColor(primary) || !isColor(accent) || (secondary !== undefined && !isColor(secondary))) fail("BAD_COLOR", "Pick valid colours.");
      patch.colors = fields.colors;
    }
    if (fields.theme !== undefined) patch.theme = fields.theme;
    if (fields.font !== undefined) {
      if (!(FONT_IDS as readonly string[]).includes(fields.font)) fail("BAD_FONT", "Pick a font from the list.");
      patch.font = fields.font === "" ? undefined : fields.font;
    }
    if (fields.regPrefix !== undefined) {
      const p = fields.regPrefix.trim().toUpperCase();
      if (!isPrefix(p)) fail("BAD_PREFIX", "The number prefix must be 2 to 4 letters (A–Z).");
      patch.regPrefix = p;
    }
    await ctx.db.patch(academyId, patch);
  },
});

/** Upload URL for a new logo (then call setLogo with the stored file). */
export const logoUploadUrl = mutation({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    await requireAccess(ctx, academyId, CAN.editAcademy);
    return await ctx.storage.generateUploadUrl();
  },
});

export const setLogo = mutation({
  args: { academyId: v.id("academies"), storageId: v.union(v.id("_storage"), v.null()) },
  handler: async (ctx, { academyId, storageId }) => {
    const { academy } = await requireAccess(ctx, academyId, CAN.editAcademy);
    if (academy.logo && academy.logo !== storageId) await ctx.storage.delete(academy.logo);
    await ctx.db.patch(academyId, { logo: storageId ?? undefined });
  },
});

/** Deletes the academy (it can be restored for 30 days). Owner only; the name must be typed. */
export const remove = mutation({
  args: { academyId: v.id("academies"), confirmName: v.string() },
  handler: async (ctx, { academyId, confirmName }) => {
    const { academy } = await requireAccess(ctx, academyId, CAN.deleteAcademy);
    if (confirmName.trim() !== academy.name) fail("NAME_MISMATCH", "Type the academy's name exactly to delete it.");
    await ctx.db.patch(academyId, { deletedAt: Date.now() });
  },
});

export const sports = query({ args: {}, handler: async () => SPORTS });

export const prefixFor = query({ args: { name: v.string() }, handler: async (_ctx, { name }) => suggestPrefix(name) });
