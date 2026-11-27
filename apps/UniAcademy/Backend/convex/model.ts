// Shared definitions: roles and what each may do, sports, colours, and the
// helpers every function uses to check who is calling.
import { getAuthUserId } from "@convex-dev/auth/server";
import { ConvexError, v, type Infer } from "convex/values";
import { components } from "./_generated/api";
import type { Doc, Id } from "./_generated/dataModel";
import type { MutationCtx, QueryCtx } from "./_generated/server";

export const ROLES = ["owner", "admin", "coach", "registrar", "viewer"] as const;
export type Role = (typeof ROLES)[number];
export const vRole = v.union(...ROLES.map((r) => v.literal(r)));
/** Roles that can be given to staff (an academy has exactly one owner). */
export const STAFF_ROLES = ["admin", "coach", "registrar", "viewer"] as const satisfies readonly Role[];
export const vStaffRole = v.union(...STAFF_ROLES.map((r) => v.literal(r)));

/** What each role may do (docs/specification.md §3). */
export const CAN = {
  editAcademy: ["owner", "admin"],
  manageStaff: ["owner", "admin"],
  deleteAcademy: ["owner"],
  registerPlayers: ["owner", "admin", "registrar"],
  /** Permanently remove a player from the academy. */
  deletePlayers: ["owner", "admin"],
  seeMedical: ["owner", "admin", "registrar", "coach"],
  /** Add evaluations (coaches for the players they can see). */
  evaluate: ["owner", "admin", "coach"],
  /** Create and change evaluation templates (Settings). */
  manageTemplates: ["owner", "admin"],
  /** Create teams and put players in them. */
  manageTeams: ["owner", "admin", "registrar"],
} as const satisfies Record<string, readonly Role[]>;

export const SPORTS = [
  "football", "futsal", "basketball", "volleyball", "handball", "tennis", "padel", "badminton",
  "table-tennis", "swimming", "athletics", "gymnastics", "karate", "taekwondo", "judo", "boxing",
  "cricket", "hockey", "rugby", "other",
] as const;

/** Fonts an academy can choose ("" = the app's own); see Shared/src/fonts.ts. */
export const FONT_IDS = ["", "cairo", "tajawal", "almarai", "ibm-plex", "readex", "noto-kufi", "poppins", "montserrat", "inter"] as const;

export const vGuardian = v.object({
  name: v.string(),
  relation: v.optional(v.string()),
  phone: v.optional(v.string()),
  /** Only when it differs from the phone. */
  whatsapp: v.optional(v.string()),
  email: v.optional(v.string()),
});

export const vMedical = v.object({
  bloodType: v.optional(v.string()),
  allergies: v.optional(v.string()),
  conditions: v.optional(v.string()),
  medication: v.optional(v.string()),
  emergencyName: v.optional(v.string()),
  emergencyPhone: v.optional(v.string()),
});

/** Sport details; which apply depends on the academy's sport (Shared/src/sports.ts). */
export const vSportDetails = v.object({
  position: v.optional(v.string()),
  /** Preferred foot or hand: left, right or both. */
  side: v.optional(v.union(v.literal("left"), v.literal("right"), v.literal("both"))),
  jersey: v.optional(v.number()),
  heightCm: v.optional(v.number()),
  weightKg: v.optional(v.number()),
  level: v.optional(v.union(v.literal("beginner"), v.literal("intermediate"), v.literal("advanced"), v.literal("elite"))),
  /** Belt, grade, stroke… whatever the sport calls it. */
  extra: v.optional(v.string()),
});

/** Main, second and accent colours (the second is newer, so older academies may not have it). */
export const vColors = v.object({ primary: v.string(), secondary: v.optional(v.string()), accent: v.string() });
/** How the academy looks: dark, light, or in its main colour. */
export const vLook = v.union(v.literal("dark"), v.literal("light"), v.literal("colored"));
export type Colors = Infer<typeof vColors>;
/** The UniApps green and gold. */
export const DEFAULT_COLORS: Colors = { primary: "#0F3D2E", secondary: "#1C6E51", accent: "#D4A72C" };

export const INVITE_DAYS = 30;

export function fail(code: string, message: string): never {
  throw new ConvexError({ code, message });
}

export function normalizeEmail(email: string): string {
  return email.trim().toLowerCase();
}

export function isEmail(email: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email);
}

/** A colour like #1A2B3C. */
export function isColor(c: string): boolean {
  return /^#[0-9a-fA-F]{6}$/.test(c);
}

/** 2 to 4 letters suggested from the academy's name ("Falcons Academy" → FA). */
export function suggestPrefix(name: string): string {
  const words = name
    .normalize("NFKD")
    .replace(/[^\p{L}\s]/gu, " ")
    .split(/\s+/)
    .filter(Boolean);
  const latin = words.map((w) => w.replace(/[^A-Za-z]/g, "")).filter(Boolean);
  let p = latin.map((w) => w[0]).join("").toUpperCase().slice(0, 4);
  if (p.length < 2) p = (latin[0] ?? "").toUpperCase().slice(0, 3);
  return p.length >= 2 ? p : "AC";
}

export function isPrefix(p: string): boolean {
  return /^[A-Z]{2,4}$/.test(p);
}

/** The signed-in user, or an error. */
export async function requireUser(ctx: QueryCtx | MutationCtx): Promise<Doc<"users">> {
  const userId = await getAuthUserId(ctx);
  if (userId === null) fail("NOT_SIGNED_IN", "Please sign in.");
  const user = await ctx.db.get(userId as Id<"users">);
  if (!user) fail("NOT_SIGNED_IN", "Please sign in.");
  return await withEmail(ctx, user);
}

/**
 * Fills in the user's email from their sign-in username when it isn't stored
 * yet (on sign-up, Convex Auth stores the username only after our sign-in
 * callback has run), and saves it when called from a mutation.
 */
export async function withEmail(ctx: QueryCtx | MutationCtx, user: Doc<"users">): Promise<Doc<"users">> {
  if (user.email) return user;
  const username = await ctx.runQuery(components.authUsername.public.getUsername, { userId: user._id });
  if (typeof username !== "string") return user;
  const email = normalizeEmail(username);
  if ("patch" in ctx.db) await (ctx as MutationCtx).db.patch(user._id, { email });
  return { ...user, email };
}

export type Access = { user: Doc<"users">; academy: Doc<"academies">; membership: Doc<"memberships"> };

/** The caller's membership of `academyId`, checked against `allowed` roles. */
export async function requireAccess(
  ctx: QueryCtx | MutationCtx,
  academyId: Id<"academies">,
  allowed: readonly Role[] = ROLES,
): Promise<Access> {
  const user = await requireUser(ctx);
  const academy = await ctx.db.get(academyId);
  if (!academy || academy.deletedAt !== undefined) fail("NOT_FOUND", "This academy doesn't exist.");
  const membership = await ctx.db
    .query("memberships")
    .withIndex("by_academy_user", (q) => q.eq("academyId", academyId).eq("userId", user._id))
    .unique();
  if (!membership) fail("NOT_FOUND", "This academy doesn't exist.");
  if (!allowed.includes(membership.role)) fail("FORBIDDEN", "Your role doesn't allow this.");
  return { user, academy, membership };
}

/** Whether invites may be accepted with an unconfirmed email (local development only). */
export function trustUnverifiedEmails(): boolean {
  return process.env.TRUST_UNVERIFIED_EMAILS === "true";
}
