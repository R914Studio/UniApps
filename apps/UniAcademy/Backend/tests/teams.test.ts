// Teams and venues end to end, and what coaches can see.
import assert from "node:assert/strict";
import { before, describe, it, type TestContext } from "node:test";
import { api } from "../convex/_generated/api.js";
import { account, backendUp, fails, run } from "./helpers.ts";

let up = false;

describe("teams", () => {
  before(async () => {
    up = await backendUp;
  });

  it("label players, and coaches see only their teams' players", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("tm-owner");
    const academyId = await owner.client.mutation(api.academies.create, { name: "Teams Academy", sport: "football" });
    const staff = async (who: string, role: "coach" | "registrar") => {
      const a = await account(who);
      await owner.client.mutation(api.staff.invite, { academyId, email: a.email, role });
      const inv = (await a.client.query(api.staff.myInvites, {})).invites[0];
      await a.client.mutation(api.staff.answerInvite, { inviteId: inv._id, accept: true });
      const me = await a.client.query(api.users.me, {});
      return { ...a, id: me!._id };
    };
    const coach = await staff("tm-coach", "coach");
    const coach2 = await staff("tm-coach2", "coach");
    const registrar = await staff("tm-registrar", "registrar");

    // Players.
    const register = (first: string) =>
      registrar.client.mutation(api.players.register, {
        academyId,
        person: { firstName: first, lastName: `Team ${run}`, birthDate: "2014-01-01", gender: "male", guardians: [], medical: {} },
        registration: { joinDate: "2026-01-01", sport: {} },
      });
    const ali = await register("Ali");
    const omar = await register("Omar");
    const sami = await register("Sami");

    // A registrar makes a team coached by `coach`, and puts players in it.
    const teamA = await registrar.client.mutation(api.teams.create, { academyId, name: "U12 A", color: "#1d6b4e", coachIds: [coach.id] });
    await registrar.client.mutation(api.teams.addPlayers, { teamId: teamA, registrationIds: [ali, omar, ali] });
    const teamB = await owner.client.mutation(api.teams.create, { academyId, name: "U10 B", color: "#9c7a1e", coachIds: [coach2.id] });
    await owner.client.mutation(api.teams.addPlayers, { teamId: teamB, registrationIds: [sami, omar] });
    await fails(registrar.client.mutation(api.teams.create, { academyId, name: "u12 a", color: "#000000", coachIds: [] }), "TEAM_EXISTS");
    await fails(registrar.client.mutation(api.teams.create, { academyId, name: "X", color: "#000000", coachIds: [registrar.id] }), "NOT_A_COACH");
    await fails(coach.client.mutation(api.teams.create, { academyId, name: "Mine", color: "#000000", coachIds: [] }), "FORBIDDEN");

    // The coach sees only their team and its players.
    assert.deepEqual((await coach.client.query(api.teams.list, { academyId })).map((x) => x.name), ["U12 A"]);
    assert.deepEqual((await coach.client.query(api.players.list, { academyId, archived: false })).map((p) => p.firstName).sort(), ["Ali", "Omar"]);
    assert.equal((await coach.client.query(api.players.get, { registrationId: ali })).person.firstName, "Ali");
    await fails(coach.client.query(api.players.get, { registrationId: sami }), "NOT_FOUND");
    await fails(coach.client.query(api.teams.get, { teamId: teamB }), "NOT_FOUND");
    const team = await coach.client.query(api.teams.get, { teamId: teamA });
    assert.equal(team.players.length, 2);
    assert.equal(team.canEdit, false);
    // …and can evaluate them now.
    const tpl = await owner.client.mutation(api.evalTemplates.create, { academyId, name: "Quick", items: ["Speed"] });
    await coach.client.mutation(api.evaluations.add, { registrationId: ali, templateId: tpl, date: "2026-11-20", criteria: [{ name: "Speed", score: 7 }] });
    await fails(coach.client.mutation(api.evaluations.add, { registrationId: sami, templateId: tpl, date: "2026-11-20", criteria: [{ name: "Speed", score: 7 }] }), "NOT_FOUND");

    // The player's teams; setting them exactly.
    assert.deepEqual((await owner.client.query(api.teams.ofPlayer, { registrationId: omar })).map((x) => x.name), ["U10 B", "U12 A"]);
    assert.deepEqual((await coach.client.query(api.teams.ofPlayer, { registrationId: omar })).map((x) => x.name), ["U12 A"]);
    await registrar.client.mutation(api.teams.setPlayerTeams, { registrationId: omar, teamIds: [teamB] });
    assert.deepEqual((await coach.client.query(api.players.list, { academyId, archived: false })).map((p) => p.firstName), ["Ali"]);
    const listed = await owner.client.query(api.players.list, { academyId, archived: false });
    assert.deepEqual(listed.find((p) => p._id === omar)?.teamIds, [teamB]);
    assert.equal(listed.find((p) => p._id === sami)?.birthDate, "2014-01-01");

    // Deleting a team keeps its players.
    await owner.client.mutation(api.teams.remove, { teamId: teamB });
    assert.equal((await owner.client.query(api.players.list, { academyId, archived: false })).length, 3);
    await owner.client.mutation(api.teams.update, { teamId: teamA, name: "Under 12 A", color: "#1d6b4e", coachIds: [coach.id] });
    assert.equal((await owner.client.query(api.teams.get, { teamId: teamA })).team.name, "Under 12 A");

    // A coach removed from the staff no longer coaches the team.
    const staffList = await owner.client.query(api.staff.list, { academyId });
    await owner.client.mutation(api.staff.remove, { membershipId: staffList.members.find((m) => m.userId === coach.id)!._id });
    assert.deepEqual((await owner.client.query(api.teams.get, { teamId: teamA })).coaches, []);
  });

  it("keeps the players table's columns", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("tm-columns");
    const academyId = await owner.client.mutation(api.academies.create, { name: "Columns Academy", sport: "football" });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).playerColumns, undefined);
    await owner.client.mutation(api.academies.setPlayerColumns, { academyId, columns: ["teams", "age", "teams", "phone"] });
    assert.deepEqual((await owner.client.query(api.academies.get, { academyId })).playerColumns, ["teams", "age", "phone"]);
    await fails(owner.client.mutation(api.academies.setPlayerColumns, { academyId, columns: ["medical"] }), "BAD_COLUMN");
    await owner.client.mutation(api.academies.setPlayerColumns, { academyId, columns: null });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).playerColumns, undefined);
  });

  it("keeps venues", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("tm-venues");
    const academyId = await owner.client.mutation(api.academies.create, { name: "Venue Academy", sport: "football" });
    const v1 = await owner.client.mutation(api.places.addVenue, { academyId, name: "Main pitch", address: "King Fahd Rd", mapUrl: "https://maps.example.com/x" });
    await owner.client.mutation(api.places.addVenue, { academyId, name: "Indoor hall" });
    await fails(owner.client.mutation(api.places.addVenue, { academyId, name: "Bad", mapUrl: "javascript:alert(1)" }), "BAD_LINK");
    await owner.client.mutation(api.places.updateVenue, { venueId: v1, name: "Main pitch (grass)", notes: "Gate 2" });
    const venues = await owner.client.query(api.places.venues, { academyId });
    assert.deepEqual(venues.map((x) => x.name), ["Indoor hall", "Main pitch (grass)"]);
    assert.equal(venues[1].address, undefined);
    await owner.client.mutation(api.places.removeVenue, { venueId: v1 });
    assert.equal((await owner.client.query(api.places.venues, { academyId })).length, 1);
  });
});
