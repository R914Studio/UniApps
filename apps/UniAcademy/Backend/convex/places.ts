// An academy's venues (training grounds and halls, used by the schedule),
// kept by the owner and admins in Settings.
import { v } from "convex/values";
import { mutation, query } from "./_generated/server";
import { CAN, fail, requireAccess } from "./model";

function cleanName(name: string, max = 40) {
  const n = name.trim().replace(/\s+/g, " ");
  if (!n) fail("NAME_REQUIRED_SHORT", "Enter a name.");
  if (n.length > max) fail("TOO_LONG", "That's too long.");
  return n;
}

// ---------------------------------------------------------------- venues

const vVenue = { name: v.string(), address: v.optional(v.string()), mapUrl: v.optional(v.string()), notes: v.optional(v.string()) };

function cleanVenue(f: { name: string; address?: string; mapUrl?: string; notes?: string }) {
  const text = (s: string | undefined, max: number) => {
    const t = (s ?? "").trim();
    if (t.length > max) fail("TOO_LONG", "That's too long.");
    return t === "" ? undefined : t;
  };
  const mapUrl = text(f.mapUrl, 500);
  if (mapUrl && !/^https?:\/\//i.test(mapUrl)) fail("BAD_LINK", "A map link starts with https://");
  return { name: cleanName(f.name, 80), address: text(f.address, 300), mapUrl, notes: text(f.notes, 500) };
}

export const venues = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    await requireAccess(ctx, academyId);
    const rows = await ctx.db.query("venues").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
    return rows.sort((a, b) => a.name.localeCompare(b.name));
  },
});

export const addVenue = mutation({
  args: { academyId: v.id("academies"), ...vVenue },
  handler: async (ctx, { academyId, ...f }) => {
    await requireAccess(ctx, academyId, CAN.editAcademy);
    return await ctx.db.insert("venues", { academyId, ...cleanVenue(f) });
  },
});

export const updateVenue = mutation({
  args: { venueId: v.id("venues"), ...vVenue },
  handler: async (ctx, { venueId, ...f }) => {
    const venue = await ctx.db.get(venueId);
    if (!venue) fail("NOT_FOUND", "That venue doesn't exist.");
    await requireAccess(ctx, venue.academyId, CAN.editAcademy);
    await ctx.db.patch(venueId, cleanVenue(f));
  },
});

export const removeVenue = mutation({
  args: { venueId: v.id("venues") },
  handler: async (ctx, { venueId }) => {
    const venue = await ctx.db.get(venueId);
    if (!venue) fail("NOT_FOUND", "That venue doesn't exist.");
    await requireAccess(ctx, venue.academyId, CAN.editAcademy);
    await ctx.db.delete(venueId);
  },
});
