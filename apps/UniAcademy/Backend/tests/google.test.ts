// Google sign-in's accounts: one account per email, and a Google-confirmed
// email takes over a password account that never confirmed it. The Google
// part itself (the redirect to Google and back) needs a real Google account;
// these call the account callbacks the way Convex Auth does, as an admin.
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { before, describe, it, type TestContext } from "node:test";
import { ConvexHttpClient } from "convex/browser";
import { makeFunctionReference } from "convex/server";
import { api } from "../convex/_generated/api.js";
import type { Id } from "../convex/_generated/dataModel.js";
import { URL, account, backendUp, run } from "./helpers.ts";

const CONFIG = new globalThis.URL("../.convex/local/default/config.json", import.meta.url);
const createUserGoogle = makeFunctionReference<"mutation", { method: { name: "google"; profile: object } }, Id<"users">>("users:createUserGoogle");
const google = (email: string, emailVerified = true) => ({
  method: { name: "google" as const, profile: { id: `g-${email}`, email, emailVerified, name: "From Google" } },
});

let up = false;
let admin: ConvexHttpClient | null = null;

describe("Google accounts", () => {
  before(async () => {
    up = (await backendUp) && existsSync(CONFIG);
    if (up) {
      admin = new ConvexHttpClient(URL);
      (admin as unknown as { setAdminAuth(k: string): void }).setAdminAuth(JSON.parse(readFileSync(CONFIG, "utf8")).adminKey);
    }
  });

  it("a confirmed Google email signs in to the password account with that email, and switches its password off", async (t: TestContext) => {
    if (!up || !admin) return t.skip("no local backend");
    const pw = await account("gl-owner");
    const me = await pw.client.query(api.users.me, {});
    const academyId = await pw.client.mutation(api.academies.create, { name: "Google Academy", sport: "football" });
    // Google confirms the same email (any case).
    const id = await admin.mutation(createUserGoogle, google(pw.email.toUpperCase()));
    assert.equal(id, me!._id, "same account, so its academies stay");
    // The password no longer gets in (someone may have signed up with this email before its owner).
    const anon = new ConvexHttpClient(URL);
    const again = await anon.mutation(api.auth.signInWithUsernamePassword, { username: pw.email, password: "a-long-test-password-1" });
    assert.notEqual(again.status, "complete");
    // The academy is still the account's, and the email now counts as confirmed (invitations can be accepted).
    assert.deepEqual((await pw.client.query(api.academies.mine, {})).map((a) => a._id), [academyId]);
    assert.equal((await pw.client.query(api.users.me, {}))!.emailVerified, true);
    // And nobody can sign up again with that email.
    const signUp = await anon.mutation(api.auth.signUpWithUsernamePassword, { username: pw.email, password: "another-long-password-2" });
    assert.deepEqual(signUp, { status: "error", userError: { error: "USERNAME_TAKEN" } });
  });

  it("a new Google email is a new account; a password sign-up can't take it", async (t: TestContext) => {
    if (!up || !admin) return t.skip("no local backend");
    const email = `gl-new-${run}@test.uniacademy`;
    const id = await admin.mutation(createUserGoogle, google(email));
    const other = await admin.mutation(createUserGoogle, google(`gl-other-${run}@test.uniacademy`));
    assert.notEqual(id, other);
    const anon = new ConvexHttpClient(URL);
    const signUp = await anon.mutation(api.auth.signUpWithUsernamePassword, { username: email.toUpperCase(), password: "a-long-test-password-1" });
    assert.deepEqual(signUp, { status: "error", userError: { error: "USERNAME_TAKEN" } });
    // Nor can a password sign-in get into the Google account.
    const signIn = await anon.mutation(api.auth.signInWithUsernamePassword, { username: email, password: "a-long-test-password-1" });
    assert.notEqual(signIn.status, "complete");
  });

  it("an email Google didn't confirm doesn't take over an account", async (t: TestContext) => {
    if (!up || !admin) return t.skip("no local backend");
    const pw = await account("gl-unconfirmed");
    const me = await pw.client.query(api.users.me, {});
    const id = await admin.mutation(createUserGoogle, google(pw.email, false));
    assert.notEqual(id, me!._id);
    // The password account still works.
    const anon = new ConvexHttpClient(URL);
    const again = await anon.mutation(api.auth.signInWithUsernamePassword, { username: pw.email, password: "a-long-test-password-1" });
    assert.equal(again.status, "complete");
  });
});
