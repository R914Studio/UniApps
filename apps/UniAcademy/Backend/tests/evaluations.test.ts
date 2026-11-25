// Evaluations end to end: who may add, change and delete them; checks; the
// suggestions from earlier evaluations; deleting a player deletes them.
import assert from "node:assert/strict";
import { before, describe, it, type TestContext } from "node:test";
import { api } from "../convex/_generated/api.js";
import { account, backendUp, fails, run } from "./helpers.ts";

let up = false;

describe("evaluations", () => {
  before(async () => {
    up = await backendUp;
  });

  it("are added, read, changed and deleted by the right people", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("e-owner");
    const academyId = await owner.client.mutation(api.academies.create, { name: "Eval Academy", sport: "football" });
    const staff = async (who: string, role: "admin" | "registrar" | "viewer") => {
      const a = await account(who);
      await owner.client.mutation(api.staff.invite, { academyId, email: a.email, role });
      const inv = (await a.client.query(api.staff.myInvites, {})).invites[0];
      await a.client.mutation(api.staff.answerInvite, { inviteId: inv._id, accept: true });
      return a;
    };
    const admin = await staff("e-admin", "admin");
    const registrar = await staff("e-registrar", "registrar");
    const viewer = await staff("e-viewer", "viewer");
    const tpl = await owner.client.mutation(api.evalTemplates.create, { academyId, name: "Basics", items: ["Speed", "Agility"] });
    const tpl2 = await owner.client.mutation(api.evalTemplates.create, { academyId, name: "Plus", items: ["Speed", "Agility", "Left foot"] });
    const registrationId = await owner.client.mutation(api.players.register, {
      academyId,
      person: { firstName: "Ali", lastName: `Eval ${run}`, birthDate: "2013-05-05", gender: "male", guardians: [], medical: {} },
      registration: { joinDate: "2026-01-01", sport: {} },
    });

    const first = await owner.client.mutation(api.evaluations.add, {
      registrationId,
      templateId: tpl,
      date: "2026-10-01",
      criteria: [{ name: "agility", score: 7 }, { name: "Speed", score: 6 }],
      notes: "Good start.",
    });
    await admin.client.mutation(api.evaluations.add, {
      registrationId,
      templateId: tpl2,
      date: "2026-11-01",
      criteria: [{ name: "Speed", score: 8 }, { name: "Agility", score: 7 }, { name: "Left foot", score: 4 }],
    });

    // Newest first; items in the template's order, with its name.
    const seen = await viewer.client.query(api.evaluations.list, { registrationId });
    assert.equal(seen.canEvaluate, false);
    assert.deepEqual(seen.evaluations.map((e) => e.date), ["2026-11-01", "2026-10-01"]);
    assert.deepEqual(seen.evaluations[1].criteria, [{ name: "Speed", score: 6 }, { name: "Agility", score: 7 }]);
    assert.equal(seen.evaluations[1].template, "Basics");
    assert.ok(seen.evaluations.every((e) => !e.canChange));

    // Registrars and viewers don't evaluate.
    const two = (s = 5, a = 5) => [{ name: "Speed", score: s }, { name: "Agility", score: a }];
    await fails(registrar.client.mutation(api.evaluations.add, { registrationId, templateId: tpl, date: "2026-11-02", criteria: two() }), "FORBIDDEN");
    await fails(viewer.client.mutation(api.evaluations.add, { registrationId, templateId: tpl, date: "2026-11-02", criteria: two() }), "FORBIDDEN");

    // Checks: scores, dates, and exactly the template's items.
    const bad = (criteria: { name: string; score: number }[], date = "2026-11-03") => owner.client.mutation(api.evaluations.add, { registrationId, templateId: tpl, date, criteria });
    await fails(bad(two(11)), "BAD_SCORE");
    await fails(bad(two(0)), "BAD_SCORE");
    await fails(bad(two(6.5)), "BAD_SCORE");
    await fails(bad(two(), "yesterday"), "BAD_DATE");
    await fails(bad([{ name: "Speed", score: 5 }]), "ITEMS_FIXED");
    await fails(bad([...two(), { name: "Heading", score: 5 }]), "ITEMS_FIXED");
    // A template from another academy can't be used.
    const other = await account("e-other");
    const otherAcademy = await other.client.mutation(api.academies.create, { name: "Other Academy", sport: "football" });
    const foreign = await other.client.mutation(api.evalTemplates.create, { academyId: otherAcademy, name: "Basics", items: ["Speed", "Agility"] });
    await fails(owner.client.mutation(api.evaluations.add, { registrationId, templateId: foreign, date: "2026-11-03", criteria: two() }), "NO_TEMPLATE");

    // Suggestions: what was used most.
    assert.deepEqual((await owner.client.query(api.evaluations.criteriaNames, { academyId })).slice(0, 2).sort(), ["Agility", "Speed"]);

    // The owner changes the admin's evaluation; the admin deletes the owner's.
    const latest = seen.evaluations[0];
    const changed = [{ name: "Speed", score: 9 }, { name: "Agility", score: 7 }, { name: "Left foot", score: 5 }];
    await owner.client.mutation(api.evaluations.update, { evaluationId: latest._id, date: latest.date, criteria: changed });
    assert.deepEqual((await owner.client.query(api.evaluations.list, { registrationId })).evaluations[0].criteria, changed);
    // Its items can't be changed.
    await fails(owner.client.mutation(api.evaluations.update, { evaluationId: latest._id, date: latest.date, criteria: [{ name: "Speed", score: 9 }] }), "ITEMS_FIXED");
    await admin.client.mutation(api.evaluations.remove, { evaluationId: first });
    assert.equal((await owner.client.query(api.evaluations.list, { registrationId })).evaluations.length, 1);

    // Deleting the player deletes their evaluations.
    await owner.client.mutation(api.players.remove, { registrationId });
    assert.deepEqual(await owner.client.query(api.evaluations.criteriaNames, { academyId }), []);
  });
});
