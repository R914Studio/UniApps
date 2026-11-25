// End-to-end checks of the backend, run against the local Convex backend
// (`npx convex dev`). They sign up real test accounts and drive the same
// functions the app uses. Skipped when no local backend is running.
import { ConvexHttpClient } from "convex/browser";
import assert from "node:assert/strict";
import { before, describe, it, type TestContext } from "node:test";
import { api } from "../convex/_generated/api.js";

const URL = process.env.VITE_CONVEX_URL ?? "http://127.0.0.1:3210";
const backendUp = fetch(`${URL}/version`).then((r) => r.ok).catch(() => false);
let up = false;
const run = Math.random().toString(36).slice(2, 8);

async function account(who: string) {
  const client = new ConvexHttpClient(URL);
  const email = `${who}-${run}@test.uniacademy`;
  const result = await client.mutation(api.auth.signUpWithUsernamePassword, { username: email, password: "a-long-test-password-1" });
  if (result.status !== "complete") throw new Error(JSON.stringify(result));
  client.setAuth(result.tokens.accessToken);
  // onSignIn stores the email.
  return { client, email };
}

async function fails(p: Promise<unknown>, code: string) {
  await assert.rejects(p, (e: { data?: { code?: string } }) => {
    assert.equal(e.data?.code, code);
    return true;
  });
}

describe("academies, staff and invites", () => {
  before(async () => {
    up = await backendUp;
  });
  it("lets an owner create an academy, invite staff, and enforces roles", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("owner");
    const coach = await account("coach");
    const admin = await account("admin");
    const stranger = await account("stranger");

    const me = await owner.client.query(api.users.me, {});
    assert.equal(me?.email, owner.email);

    const academyId = await owner.client.mutation(api.academies.create, { name: "Falcons Football Academy", sport: "football" });
    const academy = await owner.client.query(api.academies.get, { academyId });
    assert.equal(academy.role, "owner");
    assert.equal(academy.regPrefix, "FFA");
    assert.deepEqual((await owner.client.query(api.academies.mine, {})).map((a) => a.name), ["Falcons Football Academy"]);

    // Someone who isn't a member can't see it.
    await fails(stranger.client.query(api.academies.get, { academyId }), "NOT_FOUND");

    // Invite a coach and an admin; they see and accept the invitations.
    await owner.client.mutation(api.staff.invite, { academyId, email: coach.email.toUpperCase(), role: "coach" });
    await owner.client.mutation(api.staff.invite, { academyId, email: admin.email, role: "admin" });
    const coachInvites = await coach.client.query(api.staff.myInvites, {});
    assert.equal(coachInvites.invites.length, 1);
    assert.equal(coachInvites.invites[0].role, "coach");
    // The stranger can't accept somebody else's invitation.
    await fails(stranger.client.mutation(api.staff.answerInvite, { inviteId: coachInvites.invites[0]._id, accept: true }), "NOT_FOUND");
    await coach.client.mutation(api.staff.answerInvite, { inviteId: coachInvites.invites[0]._id, accept: true });
    const adminInvite = (await admin.client.query(api.staff.myInvites, {})).invites[0];
    await admin.client.mutation(api.staff.answerInvite, { inviteId: adminInvite._id, accept: true });

    const staff = await owner.client.query(api.staff.list, { academyId });
    assert.deepEqual(staff.members.map((m) => m.role), ["owner", "admin", "coach"]);
    assert.equal(staff.invites.length, 0);

    // A coach can look but not manage staff or edit the academy.
    assert.equal((await coach.client.query(api.academies.get, { academyId })).role, "coach");
    await fails(coach.client.mutation(api.staff.invite, { academyId, email: "x@test.uniacademy", role: "viewer" }), "FORBIDDEN");
    await fails(coach.client.mutation(api.academies.update, { academyId, name: "Hacked" }), "FORBIDDEN");
    assert.deepEqual((await coach.client.query(api.staff.list, { academyId })).invites, []);

    // An admin edits the academy and manages coaches, but not other admins or the owner.
    await admin.client.mutation(api.academies.update, { academyId, city: "Riyadh", colors: { primary: "#123456", accent: "#ABCDEF" } });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).city, "Riyadh");
    const coachRow = staff.members.find((m) => m.role === "coach")!;
    const ownerRow = staff.members.find((m) => m.role === "owner")!;
    const adminRow = staff.members.find((m) => m.role === "admin")!;
    await admin.client.mutation(api.staff.changeRole, { membershipId: coachRow._id, role: "registrar" });
    await fails(admin.client.mutation(api.staff.changeRole, { membershipId: coachRow._id, role: "admin" }), "FORBIDDEN");
    await fails(admin.client.mutation(api.staff.remove, { membershipId: ownerRow._id }), "FORBIDDEN");
    await fails(admin.client.mutation(api.staff.invite, { academyId, email: "y@test.uniacademy", role: "admin" }), "FORBIDDEN");
    await fails(admin.client.mutation(api.academies.remove, { academyId, confirmName: "Falcons Football Academy" }), "FORBIDDEN");

    // The owner hands over ownership to the admin.
    await owner.client.mutation(api.staff.transferOwnership, { academyId, membershipId: adminRow._id });
    assert.equal((await admin.client.query(api.academies.get, { academyId })).role, "owner");
    assert.equal((await owner.client.query(api.academies.get, { academyId })).role, "admin");

    // The new owner deletes the academy (the name must match).
    await fails(admin.client.mutation(api.academies.remove, { academyId, confirmName: "falcons" }), "NAME_MISMATCH");
    await admin.client.mutation(api.academies.remove, { academyId, confirmName: "Falcons Football Academy" });
    assert.deepEqual(await admin.client.query(api.academies.mine, {}), []);
    await fails(coach.client.query(api.academies.get, { academyId }), "NOT_FOUND");
  });

  it("checks names, sports, prefixes and colours", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("checks");
    await fails(owner.client.mutation(api.academies.create, { name: "A", sport: "football" }), "BAD_NAME");
    await fails(owner.client.mutation(api.academies.create, { name: "Sharks", sport: "quidditch" }), "BAD_SPORT");
    await fails(owner.client.mutation(api.academies.create, { name: "Sharks", sport: "swimming", regPrefix: "S1" }), "BAD_PREFIX");
    const academyId = await owner.client.mutation(api.academies.create, { name: "أكاديمية الصقور", sport: "swimming", regPrefix: "sq" });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).regPrefix, "SQ");
    await fails(owner.client.mutation(api.academies.update, { academyId, colors: { primary: "red", accent: "#000000" } }), "BAD_COLOR");
    await fails(owner.client.mutation(api.staff.invite, { academyId, email: "not-an-email", role: "viewer" }), "BAD_EMAIL");
    await owner.client.mutation(api.academies.update, { academyId, font: "cairo" });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).font, "cairo");
    assert.equal((await owner.client.query(api.academies.mine, {}))[0].font, "cairo");
    await fails(owner.client.mutation(api.academies.update, { academyId, font: "comic-sans" }), "BAD_FONT");
    await owner.client.mutation(api.academies.update, { academyId, font: "" });
    assert.equal((await owner.client.query(api.academies.get, { academyId })).font, undefined);
  });

  it("refuses everything when signed out", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const anon = new ConvexHttpClient(URL);
    await fails(anon.query(api.academies.mine, {}), "NOT_SIGNED_IN");
    assert.equal(await anon.query(api.users.me, {}), null);
  });
});
