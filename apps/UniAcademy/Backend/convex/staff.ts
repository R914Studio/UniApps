// Staff: members of an academy with their roles, and invitations by email.
//
// Rules (docs/specification.md §3): the Owner and Admins manage staff. Only
// the Owner gives or takes the Admin role. Nobody can remove or demote the
// Owner; an Admin can't remove another Admin. Anyone can leave an academy
// except its Owner (who hands ownership to an Admin first).
import { v } from "convex/values";
import { mutation, query } from "./_generated/server";
import type { Doc } from "./_generated/dataModel";
import {
  CAN,
  INVITE_DAYS,
  fail,
  isEmail,
  normalizeEmail,
  requireAccess,
  requireUser,
  trustUnverifiedEmails,
  vStaffRole,
  withEmail,
  type Role,
} from "./model";

/** Members and (for those who manage staff) pending invitations. */
export const list = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    const { membership } = await requireAccess(ctx, academyId);
    const rows = await ctx.db.query("memberships").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
    const members = [];
    for (const m of rows) {
      const found = await ctx.db.get(m.userId);
      const u = found ? await withEmail(ctx, found) : null;
      members.push({ _id: m._id, userId: m.userId, name: u?.name ?? "", email: u?.email ?? "", role: m.role, since: m.createdAt });
    }
    const order: Record<Role, number> = { owner: 0, admin: 1, coach: 2, registrar: 3, viewer: 4 };
    members.sort((a, b) => order[a.role] - order[b.role] || (a.name || a.email).localeCompare(b.name || b.email));
    const manages = (CAN.manageStaff as readonly Role[]).includes(membership.role);
    const invites = manages
      ? (await ctx.db.query("invites").withIndex("by_academy_status", (q) => q.eq("academyId", academyId).eq("status", "pending")).collect())
          .filter((i) => i.expiresAt > Date.now())
          .map((i) => ({ _id: i._id, email: i.email, role: i.role, expiresAt: i.expiresAt }))
      : [];
    return { members, invites, myRole: membership.role };
  },
});

export const invite = mutation({
  args: { academyId: v.id("academies"), email: v.string(), role: vStaffRole },
  handler: async (ctx, { academyId, email, role }) => {
    const { user, membership } = await requireAccess(ctx, academyId, CAN.manageStaff);
    if (role === "admin" && membership.role !== "owner") fail("FORBIDDEN", "Only the owner can add admins.");
    const e = normalizeEmail(email);
    if (!isEmail(e)) fail("BAD_EMAIL", "That email address doesn't look right.");
    // Already a member?
    const existingUser = await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", e)).first();
    if (existingUser) {
      const m = await ctx.db
        .query("memberships")
        .withIndex("by_academy_user", (q) => q.eq("academyId", academyId).eq("userId", existingUser._id))
        .unique();
      if (m) fail("ALREADY_MEMBER", "This person is already in the academy.");
    }
    // Replace an earlier pending invite for the same email.
    const pending = await ctx.db.query("invites").withIndex("by_email_status", (q) => q.eq("email", e).eq("status", "pending")).collect();
    for (const p of pending) {
      if (p.academyId === academyId) await ctx.db.patch(p._id, { status: "cancelled" });
    }
    const now = Date.now();
    return await ctx.db.insert("invites", {
      academyId,
      email: e,
      role,
      invitedBy: user._id,
      createdAt: now,
      expiresAt: now + INVITE_DAYS * 24 * 3600 * 1000,
      status: "pending",
    });
  },
});

export const cancelInvite = mutation({
  args: { inviteId: v.id("invites") },
  handler: async (ctx, { inviteId }) => {
    const invite = await ctx.db.get(inviteId);
    if (!invite) fail("NOT_FOUND", "This invitation doesn't exist.");
    await requireAccess(ctx, invite.academyId, CAN.manageStaff);
    if (invite.status === "pending") await ctx.db.patch(inviteId, { status: "cancelled" });
  },
});

/** Checks `actor` may change or remove `target`'s membership. */
function checkManage(actor: Doc<"memberships">, target: Doc<"memberships">) {
  if (target.role === "owner") fail("FORBIDDEN", "The owner can't be changed or removed.");
  if (target.role === "admin" && actor.role !== "owner") fail("FORBIDDEN", "Only the owner can change or remove admins.");
}

export const changeRole = mutation({
  args: { membershipId: v.id("memberships"), role: vStaffRole },
  handler: async (ctx, { membershipId, role }) => {
    const target = await ctx.db.get(membershipId);
    if (!target) fail("NOT_FOUND", "This staff member doesn't exist.");
    const { membership } = await requireAccess(ctx, target.academyId, CAN.manageStaff);
    checkManage(membership, target);
    if (role === "admin" && membership.role !== "owner") fail("FORBIDDEN", "Only the owner can add admins.");
    await ctx.db.patch(membershipId, { role });
  },
});

export const remove = mutation({
  args: { membershipId: v.id("memberships") },
  handler: async (ctx, { membershipId }) => {
    const target = await ctx.db.get(membershipId);
    if (!target) fail("NOT_FOUND", "This staff member doesn't exist.");
    const { membership } = await requireAccess(ctx, target.academyId, CAN.manageStaff);
    checkManage(membership, target);
    await ctx.db.delete(membershipId);
    for (const t of await ctx.db.query("teams").withIndex("by_academy", (q) => q.eq("academyId", target.academyId)).collect()) {
      if (t.coachIds.includes(target.userId)) await ctx.db.patch(t._id, { coachIds: t.coachIds.filter((id) => id !== target.userId) });
    }
  },
});

/** Leave an academy yourself. */
export const leave = mutation({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    const { membership } = await requireAccess(ctx, academyId);
    if (membership.role === "owner") fail("OWNER_CANT_LEAVE", "Hand ownership to an admin before leaving.");
    await ctx.db.delete(membership._id);
  },
});

/** Owner hands the academy to an Admin (and becomes an Admin). */
export const transferOwnership = mutation({
  args: { academyId: v.id("academies"), membershipId: v.id("memberships") },
  handler: async (ctx, { academyId, membershipId }) => {
    const { membership, academy } = await requireAccess(ctx, academyId, CAN.deleteAcademy);
    const target = await ctx.db.get(membershipId);
    if (!target || target.academyId !== academyId) fail("NOT_FOUND", "This staff member doesn't exist.");
    if (target.role !== "admin") fail("NOT_ADMIN", "Ownership can only go to an admin.");
    await ctx.db.patch(target._id, { role: "owner" });
    await ctx.db.patch(membership._id, { role: "admin" });
    await ctx.db.patch(academy._id, { ownerId: target.userId });
  },
});

/** Invitations waiting for you (by your email address). */
export const myInvites = query({
  args: {},
  handler: async (ctx) => {
    const user = await requireUser(ctx);
    if (!user.email) return { invites: [], canAccept: false };
    const pending = await ctx.db.query("invites").withIndex("by_email_status", (q) => q.eq("email", user.email!).eq("status", "pending")).collect();
    const out = [];
    for (const i of pending) {
      if (i.expiresAt <= Date.now()) continue;
      const a = await ctx.db.get(i.academyId);
      if (!a || a.deletedAt !== undefined) continue;
      const by = await ctx.db.get(i.invitedBy);
      out.push({ _id: i._id, academyName: a.name, sport: a.sport, role: i.role, invitedBy: by?.name || by?.email || "" });
    }
    return { invites: out, canAccept: user.emailVerified || trustUnverifiedEmails() };
  },
});

export const answerInvite = mutation({
  args: { inviteId: v.id("invites"), accept: v.boolean() },
  handler: async (ctx, { inviteId, accept }) => {
    const user = await requireUser(ctx);
    const invite = await ctx.db.get(inviteId);
    if (!invite || invite.status !== "pending" || invite.expiresAt <= Date.now() || invite.email !== user.email) {
      fail("NOT_FOUND", "This invitation is no longer available.");
    }
    if (!accept) {
      await ctx.db.patch(inviteId, { status: "declined" });
      return null;
    }
    // An invite goes to an email address: it may only be accepted by
    // someone who has proven that address is theirs.
    if (!user.emailVerified && !trustUnverifiedEmails()) {
      fail("EMAIL_NOT_CONFIRMED", "Confirm your email address first.");
    }
    const existing = await ctx.db
      .query("memberships")
      .withIndex("by_academy_user", (q) => q.eq("academyId", invite.academyId).eq("userId", user._id))
      .unique();
    if (!existing) {
      await ctx.db.insert("memberships", { academyId: invite.academyId, userId: user._id, role: invite.role, createdAt: Date.now() });
    }
    await ctx.db.patch(inviteId, { status: "accepted" });
    return invite.academyId;
  },
});
