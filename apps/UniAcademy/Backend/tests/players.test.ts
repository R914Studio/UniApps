// Players end to end: numbers, roles, the shared person across two
// academies, the existing-person check, archive and delete.
import assert from "node:assert/strict";
import { before, describe, it, type TestContext } from "node:test";
import { api } from "../convex/_generated/api.js";
import type { Id } from "../convex/_generated/dataModel.js";
import { account, backendUp, fails, run } from "./helpers.ts";

let up = false;

const omar = {
  firstName: "Omar",
  // Unique per run: the local database keeps earlier runs' players.
  lastName: `Al-Harbi ${run}`,
  otherName: "عمر الحربي",
  birthDate: "2014-03-09",
  gender: "male" as const,
  nationality: "Saudi",
  guardians: [{ name: "Khalid Al-Harbi", relation: "Father", phone: "+966 55 123 4567" }],
  medical: { bloodType: "O+", allergies: "Peanuts" },
};
const reg = (extra = {}) => ({ joinDate: "2026-09-01", sport: { position: "Midfielder", side: "right" as const, jersey: 8 }, ...extra });

async function join(owner: Awaited<ReturnType<typeof account>>, academyId: Id<"academies">, who: string, role: "registrar" | "viewer" | "coach") {
  const a = await account(who);
  await owner.client.mutation(api.staff.invite, { academyId, email: a.email, role });
  const inv = (await a.client.query(api.staff.myInvites, {})).invites[0];
  await a.client.mutation(api.staff.answerInvite, { inviteId: inv._id, accept: true });
  return a;
}

describe("players", () => {
  before(async () => {
    up = await backendUp;
  });

  it("registers, numbers, shares between academies and respects roles", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    // Academy 1 with a registrar, a viewer and a coach.
    const owner1 = await account("p-owner1");
    const a1 = await owner1.client.mutation(api.academies.create, { name: "Falcons Football", sport: "football" });
    const registrar = await join(owner1, a1, "p-registrar", "registrar");
    const viewer = await join(owner1, a1, "p-viewer", "viewer");
    const coach = await join(owner1, a1, "p-coach", "coach");

    // Numbers count up; a custom one is kept and can't be used twice.
    const r1 = await registrar.client.mutation(api.players.register, { academyId: a1, person: omar, registration: reg() });
    const r2 = await registrar.client.mutation(api.players.register, {
      academyId: a1,
      person: { ...omar, firstName: "Sara", gender: "female", guardians: [], idNumber: undefined },
      registration: reg(),
    });
    const r3 = await registrar.client.mutation(api.players.register, {
      academyId: a1,
      person: { ...omar, firstName: "Yousef", guardians: [] },
      registration: reg({ regNumber: "old-17" }),
    });
    const nums = (await owner1.client.query(api.players.list, { academyId: a1, archived: false })).map((p) => p.regNumber).sort();
    assert.deepEqual(nums, ["FF-0001", "FF-0002", "OLD-17"]);
    await fails(registrar.client.mutation(api.players.update, { registrationId: r2, person: { ...omar, firstName: "Sara", gender: "female", guardians: [] }, registration: reg({ regNumber: "OLD-17" }) }), "NUMBER_TAKEN");

    // A viewer sees players but not medical details, and can't change anything.
    const seen = await viewer.client.query(api.players.get, { registrationId: r1 });
    assert.equal(seen.person.firstName, "Omar");
    assert.equal(seen.person.medical, null);
    assert.equal(seen.canEdit, false);
    await fails(viewer.client.mutation(api.players.update, { registrationId: r1, person: omar, registration: reg() }), "FORBIDDEN");
    assert.equal((await registrar.client.query(api.players.get, { registrationId: r1 })).person.medical?.allergies, "Peanuts");

    // A coach sees only their teams' players (no teams yet: none).
    assert.deepEqual(await coach.client.query(api.players.list, { academyId: a1, archived: false }), []);
    await fails(coach.client.query(api.players.get, { registrationId: r1 }), "NOT_FOUND");

    // Academy 2 registers the same boy: typed a little differently, it's found.
    const owner2 = await account("p-owner2");
    const a2 = await owner2.client.mutation(api.academies.create, { name: "Sharks Swimming", sport: "swimming", country: "SA" });
    const typed = { ...omar, firstName: "omar", lastName: `al harbi ${run.toUpperCase()}`, guardians: [{ name: "Khalid", phone: "0551234567" }], medical: {} };
    const found = await owner2.client.query(api.players.findMatches, {
      academyId: a2,
      firstName: typed.firstName,
      lastName: typed.lastName,
      birthDate: typed.birthDate,
      guardianPhones: ["0551234567"],
    });
    assert.equal(found.length, 1);
    assert.deepEqual(Object.keys(found[0]).sort(), ["birthYear", "name", "personId", "phoneEnding", "registrationHere", "thumbUrl"]);
    assert.equal(found[0].phoneEnding, "567");
    assert.equal(found[0].registrationHere, null);
    // Name and birth date alone aren't enough to suggest someone.
    assert.deepEqual(
      await owner2.client.query(api.players.findMatches, { academyId: a2, firstName: "Omar", lastName: omar.lastName, birthDate: "2014-03-09", guardianPhones: [] }),
      [],
    );
    // Linking needs details that really match.
    await fails(
      owner2.client.mutation(api.players.register, { academyId: a2, person: { ...typed, birthDate: "2015-01-01" }, registration: reg(), usePersonId: found[0].personId }),
      "NOT_A_MATCH",
    );
    const r2a = await owner2.client.mutation(api.players.register, { academyId: a2, person: typed, registration: reg({ sport: { extra: "Freestyle" } }), usePersonId: found[0].personId });
    // The shared record kept its original details and medical information.
    const inA2 = await owner2.client.query(api.players.get, { registrationId: r2a });
    assert.equal(inA2.person.firstName, "Omar");
    assert.equal(inA2.person.medical?.bloodType, "O+");
    assert.equal(inA2.registration.regNumber, "SS-0001");
    await fails(owner2.client.mutation(api.players.register, { academyId: a2, person: typed, registration: reg(), usePersonId: found[0].personId }), "ALREADY_REGISTERED");

    // A change to shared details in academy 2 shows in academy 1, without saying who.
    await owner2.client.mutation(api.players.update, { registrationId: r2a, person: { ...omar, phone: "+966 50 000 1111" }, registration: reg({ sport: { extra: "Freestyle" } }) });
    const again = await owner1.client.query(api.players.get, { registrationId: r1 });
    assert.equal(again.person.phone, "+966500001111", "kept in full international form");
    assert.equal(again.person.guardians[0].whatsapp, "+966551234567", "WhatsApp left empty is the phone");
    assert.equal(again.lastChange.by, null);
    assert.equal(again.registration.sport.position, "Midfielder");

    // Archive and restore.
    await registrar.client.mutation(api.players.archive, { registrationId: r3, archived: true });
    assert.equal((await owner1.client.query(api.players.list, { academyId: a1, archived: false })).length, 2);
    assert.equal((await owner1.client.query(api.players.list, { academyId: a1, archived: true }))[0].firstName, "Yousef");
    await registrar.client.mutation(api.players.archive, { registrationId: r3, archived: false });

    // Only owners and admins delete; the person stays while another academy has them.
    await fails(registrar.client.mutation(api.players.remove, { registrationId: r1 }), "FORBIDDEN");
    await owner2.client.mutation(api.players.remove, { registrationId: r2a });
    assert.equal((await owner1.client.query(api.players.get, { registrationId: r1 })).person.firstName, "Omar");
    await owner1.client.mutation(api.players.remove, { registrationId: r1 });
    assert.deepEqual(
      await owner2.client.query(api.players.findMatches, { academyId: a2, firstName: "Omar", lastName: omar.lastName, birthDate: "2014-03-09", guardianPhones: ["0551234567"] }),
      [],
    );
  });

  it("checks what's entered", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("p-checks");
    const a = await owner.client.mutation(api.academies.create, { name: "Checks Academy", sport: "karate" });
    const bad = (person: object, registration = reg()) => owner.client.mutation(api.players.register, { academyId: a, person: { ...omar, ...person }, registration });
    await fails(bad({ firstName: " " }), "NAME_REQUIRED");
    await fails(bad({ birthDate: "2014-02-30" }), "BAD_BIRTH_DATE");
    await fails(bad({ birthDate: "2099-01-01" }), "BAD_BIRTH_DATE");
    await fails(bad({ email: "nope" }), "BAD_EMAIL");
    await fails(bad({ guardians: [{ name: "", phone: "+966551234567" }] }), "GUARDIAN_NAME");
    await fails(bad({ phone: "+9661" }), "BAD_PHONE");
    // No country set for this academy: a number typed at home can't be understood.
    await fails(bad({ phone: "0512345678" }), "PHONE_NEEDS_COUNTRY");
    await fails(bad({}, reg({ sport: { heightCm: 900 } })), "BAD_HEIGHT");
    await fails(bad({}, reg({ regNumber: "has space" })), "BAD_NUMBER");
  });
});
