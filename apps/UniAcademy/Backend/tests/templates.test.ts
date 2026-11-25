// Evaluation templates end to end: who may create and change them, checks,
// and evaluations remembering the template they came from.
import assert from "node:assert/strict";
import { before, describe, it, type TestContext } from "node:test";
import { api } from "../convex/_generated/api.js";
import { account, backendUp, fails, run } from "./helpers.ts";

let up = false;

describe("evaluation templates", () => {
  before(async () => {
    up = await backendUp;
  });

  it("are made by coaches and managers, and used for evaluations", async (t: TestContext) => {
    if (!up) return t.skip("no local backend");
    const owner = await account("t-owner");
    const academyId = await owner.client.mutation(api.academies.create, { name: "Template Academy", sport: "football" });
    const staff = async (who: string, role: "admin" | "coach" | "registrar") => {
      const a = await account(who);
      await owner.client.mutation(api.staff.invite, { academyId, email: a.email, role });
      const inv = (await a.client.query(api.staff.myInvites, {})).invites[0];
      await a.client.mutation(api.staff.answerInvite, { inviteId: inv._id, accept: true });
      return a;
    };
    const coach = await staff("t-coach", "coach");
    const coach2 = await staff("t-coach2", "coach");
    const registrar = await staff("t-registrar", "registrar");

    // The owner and admins make templates (in Settings); names are tidied, empty items dropped.
    const admin = await staff("t-admin", "admin");
    const fitness = await admin.client.mutation(api.evalTemplates.create, { academyId, name: " Monthly  fitness ", items: ["Speed", "Agility ", "", "Stamina"] });
    await owner.client.mutation(api.evalTemplates.create, { academyId, name: "Goalkeeper skills", items: ["Diving", "Handling", "Kicking"] });
    const list = await coach2.client.query(api.evalTemplates.list, { academyId });
    assert.deepEqual(list.map((x) => x.name), ["Goalkeeper skills", "Monthly fitness"]);
    assert.deepEqual(list[1].items, ["Speed", "Agility", "Stamina"]);
    // Coaches use them but don't create or change them.
    assert.equal(list[1].canChange, false);
    await fails(coach.client.mutation(api.evalTemplates.create, { academyId, name: "Mine", items: ["Speed"] }), "FORBIDDEN");
    await fails(coach2.client.mutation(api.evalTemplates.update, { templateId: fitness, name: "Mine", items: ["Speed"] }), "FORBIDDEN");
    await owner.client.mutation(api.evalTemplates.update, { templateId: fitness, name: "Monthly fitness", items: ["Speed", "Agility", "Stamina", "Strength"] });

    // Registrars don't evaluate, so they don't see or make templates.
    await fails(registrar.client.query(api.evalTemplates.list, { academyId }), "FORBIDDEN");
    await fails(registrar.client.mutation(api.evalTemplates.create, { academyId, name: "X", items: ["Y"] }), "FORBIDDEN");

    // Checks.
    await fails(admin.client.mutation(api.evalTemplates.create, { academyId, name: "monthly FITNESS", items: ["Speed"] }), "TEMPLATE_EXISTS");
    await fails(admin.client.mutation(api.evalTemplates.create, { academyId, name: "  ", items: ["Speed"] }), "TEMPLATE_NAME");
    await fails(admin.client.mutation(api.evalTemplates.create, { academyId, name: "Empty", items: [" "] }), "NO_CRITERIA");
    await fails(admin.client.mutation(api.evalTemplates.create, { academyId, name: "Twice", items: ["Speed", "speed"] }), "DUPLICATE_CRITERION");

    // An evaluation remembers its template, even after the template is deleted.
    const registrationId = await owner.client.mutation(api.players.register, {
      academyId,
      person: { firstName: "Tamer", lastName: `Tpl ${run}`, birthDate: "2012-02-02", gender: "male", guardians: [], medical: {} },
      registration: { joinDate: "2026-01-01", sport: {} },
    });
    const scores = ["Speed", "Agility", "Stamina", "Strength"].map((name) => ({ name, score: 7 }));
    await owner.client.mutation(api.evaluations.add, { registrationId, templateId: fitness, date: "2026-11-20", criteria: scores });
    await owner.client.mutation(api.evalTemplates.remove, { templateId: fitness });
    const evs = await owner.client.query(api.evaluations.list, { registrationId });
    assert.equal(evs.evaluations[0].template, "Monthly fitness");
    assert.deepEqual((await owner.client.query(api.evalTemplates.list, { academyId })).map((x) => x.name), ["Goalkeeper skills"]);
  });
});
