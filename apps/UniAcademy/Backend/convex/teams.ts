// Teams (docs/specification.md §6): labels for players. A player can be in
// any number of teams; deleting a team never deletes players. Coaches are
// assigned to teams, and see only their teams and those teams' players.
import { v } from "convex/values";
import { mutation, query, type MutationCtx, type QueryCtx } from "./_generated/server";
import type { Doc, Id } from "./_generated/dataModel";
import { CAN, fail, isColor, requireAccess, type Access } from "./model";

/** The teams a coach coaches in this academy. */
export async function coachTeams(ctx: QueryCtx | MutationCtx, academyId: Id<"academies">, userId: Id<"users">) {
  const all = await ctx.db.query("teams").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
  return all.filter((t) => t.coachIds.includes(userId));
}

/** The registrations in any of the coach's teams. */
export async function coachPlayers(ctx: QueryCtx | MutationCtx, academyId: Id<"academies">, userId: Id<"users">): Promise<Set<Id<"registrations">>> {
  const out = new Set<Id<"registrations">>();
  for (const t of await coachTeams(ctx, academyId, userId)) {
    for (const m of await ctx.db.query("teamMembers").withIndex("by_team", (q) => q.eq("teamId", t._id)).collect()) out.add(m.registrationId);
  }
  return out;
}

async function getTeam(ctx: QueryCtx | MutationCtx, teamId: Id<"teams">, allowed?: readonly Access["membership"]["role"][]) {
  const team = await ctx.db.get(teamId);
  if (!team) fail("NOT_FOUND", "This team doesn't exist.");
  const access = await requireAccess(ctx, team.academyId, allowed);
  if (access.membership.role === "coach" && !team.coachIds.includes(access.user._id)) fail("NOT_FOUND", "This team doesn't exist.");
  return { team, access };
}

async function cleanTeam(
  ctx: MutationCtx,
  academyId: Id<"academies">,
  f: { name: string; color: string; coachIds: Id<"users">[] },
  except?: Id<"teams">,
) {
  const name = f.name.trim().replace(/\s+/g, " ");
  if (!name) fail("TEAM_NAME", "Give the team a name.");
  if (name.length > 60) fail("TOO_LONG", "That's too long.");
  const same = (await ctx.db.query("teams").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect()).find(
    (t) => t._id !== except && t.name.toLowerCase() === name.toLowerCase(),
  );
  if (same) fail("TEAM_EXISTS", "There's already a team with this name.");
  if (!isColor(f.color)) fail("BAD_COLOR", "Pick a valid colour.");
  // Coaches must be staff who coach (or run) the academy.
  const coachIds = [...new Set(f.coachIds)];
  for (const id of coachIds) {
    const m = await ctx.db.query("memberships").withIndex("by_academy_user", (q) => q.eq("academyId", academyId).eq("userId", id)).unique();
    if (!m || !["coach", "admin", "owner"].includes(m.role)) fail("NOT_A_COACH", "Only coaches, admins or the owner can coach a team.");
  }
  return { name, color: f.color, coachIds };
}

const vTeamFields = {
  name: v.string(),
  color: v.string(),
  coachIds: v.array(v.id("users")),
};

/** The academy's teams (a coach: only theirs), with player counts. */
export const list = query({
  args: { academyId: v.id("academies") },
  handler: async (ctx, { academyId }) => {
    const access = await requireAccess(ctx, academyId);
    let teams = await ctx.db.query("teams").withIndex("by_academy", (q) => q.eq("academyId", academyId)).collect();
    if (access.membership.role === "coach") teams = teams.filter((t) => t.coachIds.includes(access.user._id));
    const out = [];
    for (const t of teams) {
      const members = await ctx.db.query("teamMembers").withIndex("by_team", (q) => q.eq("teamId", t._id)).collect();
      let active = 0;
      for (const m of members) {
        const r = await ctx.db.get(m.registrationId);
        if (r && r.archivedAt === undefined) active++;
      }
      const coaches = [];
      for (const id of t.coachIds) {
        const u = await ctx.db.get(id);
        if (u) coaches.push(u.name || u.email || "");
      }
      out.push({ ...t, players: active, coaches });
    }
    return out.sort((a, b) => a.name.localeCompare(b.name));
  },
});

/** A team with its players. */
export const get = query({
  args: { teamId: v.id("teams") },
  handler: async (ctx, { teamId }) => {
    const { team, access } = await getTeam(ctx, teamId);
    const members = await ctx.db.query("teamMembers").withIndex("by_team", (q) => q.eq("teamId", teamId)).collect();
    const players = [];
    for (const m of members) {
      const r = await ctx.db.get(m.registrationId);
      if (!r || r.archivedAt !== undefined) continue;
      const p = await ctx.db.get(r.personId);
      if (!p) continue;
      players.push({
        _id: r._id,
        regNumber: r.regNumber,
        firstName: p.firstName,
        lastName: p.lastName,
        otherName: p.otherName ?? "",
        birthDate: p.birthDate,
        position: r.sport.position ?? "",
        jersey: r.sport.jersey,
        thumbUrl: p.thumb ? await ctx.storage.getUrl(p.thumb) : null,
      });
    }
    players.sort((a, b) => (a.jersey ?? 999) - (b.jersey ?? 999) || a.firstName.localeCompare(b.firstName));
    const coaches = [];
    for (const id of team.coachIds) {
      const u = await ctx.db.get(id);
      if (u) coaches.push({ _id: u._id, name: u.name || u.email || "" });
    }
    return {
      team,
      players,
      coaches,
      canEdit: (CAN.manageTeams as readonly string[]).includes(access.membership.role),
    };
  },
});

export const create = mutation({
  args: { academyId: v.id("academies"), ...vTeamFields },
  handler: async (ctx, { academyId, ...f }) => {
    await requireAccess(ctx, academyId, CAN.manageTeams);
    const now = Date.now();
    return await ctx.db.insert("teams", { academyId, ...(await cleanTeam(ctx, academyId, f)), createdAt: now, updatedAt: now });
  },
});

export const update = mutation({
  args: { teamId: v.id("teams"), ...vTeamFields },
  handler: async (ctx, { teamId, ...f }) => {
    const { team } = await getTeam(ctx, teamId, CAN.manageTeams);
    await ctx.db.patch(teamId, { ...(await cleanTeam(ctx, team.academyId, f, teamId)), updatedAt: Date.now() });
  },
});

/** Deletes the team; its players stay (it was only a label). */
export const remove = mutation({
  args: { teamId: v.id("teams") },
  handler: async (ctx, { teamId }) => {
    await getTeam(ctx, teamId, CAN.manageTeams);
    for (const m of await ctx.db.query("teamMembers").withIndex("by_team", (q) => q.eq("teamId", teamId)).collect()) await ctx.db.delete(m._id);
    await ctx.db.delete(teamId);
  },
});

/** Puts players in the team (already-members are left as they are). */
export const addPlayers = mutation({
  args: { teamId: v.id("teams"), registrationIds: v.array(v.id("registrations")) },
  handler: async (ctx, { teamId, registrationIds }) => {
    const { team } = await getTeam(ctx, teamId, CAN.manageTeams);
    const existing = new Set((await ctx.db.query("teamMembers").withIndex("by_team", (q) => q.eq("teamId", teamId)).collect()).map((m) => m.registrationId));
    for (const id of new Set(registrationIds)) {
      const r = await ctx.db.get(id);
      if (!r || r.academyId !== team.academyId) fail("NOT_FOUND", "That player doesn't exist.");
      if (!existing.has(id)) await ctx.db.insert("teamMembers", { academyId: team.academyId, teamId, registrationId: id });
    }
  },
});

export const removePlayer = mutation({
  args: { teamId: v.id("teams"), registrationId: v.id("registrations") },
  handler: async (ctx, { teamId, registrationId }) => {
    await getTeam(ctx, teamId, CAN.manageTeams);
    const m = await ctx.db
      .query("teamMembers")
      .withIndex("by_registration", (q) => q.eq("registrationId", registrationId))
      .filter((q) => q.eq(q.field("teamId"), teamId))
      .first();
    if (m) await ctx.db.delete(m._id);
  },
});

/** The teams a player is in (that the caller can see). */
export const ofPlayer = query({
  args: { registrationId: v.id("registrations") },
  handler: async (ctx, { registrationId }) => {
    const reg = await ctx.db.get(registrationId);
    if (!reg) fail("NOT_FOUND", "This player doesn't exist.");
    const access = await requireAccess(ctx, reg.academyId);
    const rows = await ctx.db.query("teamMembers").withIndex("by_registration", (q) => q.eq("registrationId", registrationId)).collect();
    const teams: Doc<"teams">[] = [];
    for (const m of rows) {
      const t = await ctx.db.get(m.teamId);
      if (t && (access.membership.role !== "coach" || t.coachIds.includes(access.user._id))) teams.push(t);
    }
    return teams.sort((a, b) => a.name.localeCompare(b.name)).map((t) => ({ _id: t._id, name: t.name, color: t.color }));
  },
});

/** Sets exactly which teams a player is in. */
export const setPlayerTeams = mutation({
  args: { registrationId: v.id("registrations"), teamIds: v.array(v.id("teams")) },
  handler: async (ctx, { registrationId, teamIds }) => {
    const reg = await ctx.db.get(registrationId);
    if (!reg) fail("NOT_FOUND", "This player doesn't exist.");
    await requireAccess(ctx, reg.academyId, CAN.manageTeams);
    const wanted = new Set(teamIds);
    for (const id of wanted) {
      const t = await ctx.db.get(id);
      if (!t || t.academyId !== reg.academyId) fail("NOT_FOUND", "That team doesn't exist.");
    }
    const rows = await ctx.db.query("teamMembers").withIndex("by_registration", (q) => q.eq("registrationId", registrationId)).collect();
    for (const m of rows) if (!wanted.has(m.teamId)) await ctx.db.delete(m._id);
    const have = new Set(rows.map((m) => m.teamId));
    for (const id of wanted) if (!have.has(id)) await ctx.db.insert("teamMembers", { academyId: reg.academyId, teamId: id, registrationId });
  },
});
