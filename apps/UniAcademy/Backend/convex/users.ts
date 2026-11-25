// The people who sign in.
import { v } from "convex/values";
import { getAuthUserId } from "@convex-dev/auth/server";
import { components } from "./_generated/api";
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
