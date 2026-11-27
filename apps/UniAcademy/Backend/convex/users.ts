// The people who sign in.
import { v } from "convex/values";
import { getAuthUserId } from "@convex-dev/auth/server";
import { vGoogleProfile } from "@convex-dev/auth/methods/google/server";
import { components } from "./_generated/api";
import type { Id } from "./_generated/dataModel";
import { internalMutation, mutation, query } from "./_generated/server";
import { normalizeEmail, requireUser, withEmail } from "./model";

const passwordMethod = v.object({ name: v.literal("usernamePassword"), profile: v.object({}) });

/** Convex Auth: a new password account. */
export const createUserPassword = internalMutation({
  args: { method: passwordMethod },
  returns: v.id("users"),
  handler: async (ctx) => ctx.db.insert("users", { emailVerified: false, createdAt: Date.now() }),
});

/** Convex Auth: every password sign-in. The username is the email address. */
export const onSignInPassword = internalMutation({
  args: { method: passwordMethod, userId: v.id("users") },
  returns: v.null(),
  handler: async (ctx, { userId }) => {
    const username = await ctx.runQuery(components.authUsername.public.getUsername, { userId });
    const email = typeof username === "string" ? normalizeEmail(username) : undefined;
    const user = await ctx.db.get(userId);
    if (user && email && user.email !== email) {
      await ctx.db.patch(userId, { email });
    }
    return null;
  },
});

const googleMethod = v.object({ name: v.literal("google"), profile: vGoogleProfile });

/**
 * Convex Auth: the first Google sign-in of a Google account.
 *
 * Emails are kept to one account each by Convex Auth's username registry
 * (password accounts use their email as the username), so a Google account
 * reserves its email there too: a later password sign-up with that email is
 * refused as taken.
 *
 * If Google confirms an email that an account here already has, the Google
 * account signs in to that account, so its academies stay with it. A
 * password account's email was never confirmed (anyone could have signed up
 * with it), so its password is replaced with a random one nobody knows: only
 * the person who proved the email with Google gets in from then on.
 */
export const createUserGoogle = internalMutation({
  args: { method: googleMethod },
  returns: v.id("users"),
  handler: async (ctx, { method: { profile } }) => {
    const email = profile.email ? normalizeEmail(profile.email) : undefined;
    let existing = email ? await ctx.db.query("users").withIndex("by_email", (q) => q.eq("email", email)).first() : null;
    if (!existing && email) {
      // A password account whose email isn't copied onto it yet.
      const id = await ctx.runQuery(components.authUsername.public.getUserIdByUsername, { username: email });
      existing = id ? await ctx.db.get(id as Id<"users">) : null;
    }
    if (existing && profile.emailVerified) {
      if (!existing.emailVerified) {
        await ctx.runMutation(components.authPassword.public._internal_dangerous_setPassword, { userId: existing._id, password: randomSecret(), minimumLength: 8 });
      }
      await ctx.db.patch(existing._id, { email, emailVerified: true, name: existing.name || profile.name?.slice(0, 80) });
      return existing._id;
    }
    // An email another account has, that Google didn't confirm, isn't taken over.
    const own = existing ? undefined : email;
    const userId = await ctx.db.insert("users", {
      name: profile.name?.slice(0, 80),
      email: own,
      emailVerified: profile.emailVerified && own !== undefined,
      createdAt: Date.now(),
    });
    if (own) {
      await ctx.runMutation(components.authUsername.public.setUsername, { userId, username: own });
      // A password nobody knows, so a password sign-in with this email is simply refused.
      await ctx.runMutation(components.authPassword.public._internal_dangerous_setPassword, { userId, password: randomSecret(), minimumLength: 8 });
    }
    return userId;
  },
});

/** A password nobody knows (Convex seeds its randomness per call, out of reach of callers). */
function randomSecret(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(32));
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

/** Convex Auth: every Google sign-in. Keeps the confirmed email up to date. */
export const onSignInGoogle = internalMutation({
  args: { method: googleMethod, userId: v.id("users") },
  returns: v.null(),
  handler: async (ctx, { method: { profile }, userId }) => {
    const user = await ctx.db.get(userId);
    if (!user) return null;
    if (!user.name && profile.name) await ctx.db.patch(userId, { name: profile.name.slice(0, 80) });
    return null;
  },
});

/** The signed-in user, or null. */
export const me = query({
  args: {},
  handler: async (ctx) => {
    const userId = await getAuthUserId(ctx);
    if (userId === null) return null;
    const found = await ctx.db.get(userId);
    if (!found) return null;
    const user = await withEmail(ctx, found);
    return { _id: user._id, name: user.name ?? "", email: user.email ?? "", emailVerified: user.emailVerified, language: user.language };
  },
});

export const updateProfile = mutation({
  args: { name: v.optional(v.string()), language: v.optional(v.union(v.literal("en"), v.literal("ar"))) },
  handler: async (ctx, { name, language }) => {
    const user = await requireUser(ctx);
    await ctx.db.patch(user._id, {
      ...(name !== undefined ? { name: name.trim().slice(0, 80) } : {}),
      ...(language !== undefined ? { language } : {}),
    });
  },
});

/** Which sign-in methods this backend offers (Google once its OAuth client is set). */
export const signInOptions = query({
  args: {},
  handler: async () => {
    const id = process.env.AUTH_GOOGLE_CLIENT_ID;
    return { google: !!id && id !== "not-set" };
  },
});
