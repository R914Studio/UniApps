// Shared bits for the end-to-end tests: test accounts on the local backend.
import assert from "node:assert/strict";
import { ConvexHttpClient } from "convex/browser";
import { api } from "../convex/_generated/api.js";

export const URL = process.env.VITE_CONVEX_URL ?? "http://127.0.0.1:3210";
export const backendUp = fetch(`${URL}/version`).then((r) => r.ok).catch(() => false);
/** Different for every test run, so runs don't find each other's test players. */
export const run = Math.random().toString(36).slice(2, 8);

/** A new account, signed in. */
export async function account(who: string) {
  const client = new ConvexHttpClient(URL);
  const email = `${who}-${run}@test.uniacademy`;
  const result = await client.mutation(api.auth.signUpWithUsernamePassword, { username: email, password: "a-long-test-password-1" });
  if (result.status !== "complete") throw new Error(JSON.stringify(result));
  client.setAuth(result.tokens.accessToken);
  return { client, email };
}

export async function fails(p: Promise<unknown>, code: string) {
  await assert.rejects(p, (e: { data?: { code?: string } }) => {
    assert.equal(e.data?.code, code);
    return true;
  });
}
