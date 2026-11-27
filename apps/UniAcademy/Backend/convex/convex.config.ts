// The Convex app and the parts it uses: Convex Auth's core, the components
// behind password sign-in (passwords, and usernames: the account's email
// address is stored as its username for now, see auth.ts), and Google
// sign-in. Google's OAuth client comes from the deployment's settings
// AUTH_GOOGLE_CLIENT_ID and AUTH_GOOGLE_CLIENT_SECRET; its callback is
// <site url>/oauth/google/callback.
import { defineApp } from "convex/server";
import { v } from "convex/values";
import auth from "@convex-dev/auth/convex.config";
import authPassword from "@convex-dev/auth/components/password/convex.config";
import authUsername from "@convex-dev/auth/components/username/convex.config";
import authGoogle from "@convex-dev/auth/components/google/convex.config";

// "not-set" (the value until Google's client exists) hides the Google button.
const app = defineApp({
  env: {
    AUTH_GOOGLE_CLIENT_ID: v.string(),
    AUTH_GOOGLE_CLIENT_SECRET: v.string(),
  },
});
app.use(auth);
app.use(authPassword);
app.use(authUsername);
app.use(authGoogle, {
  httpPrefix: "/oauth/google",
  env: {
    CLIENT_ID: app.env.AUTH_GOOGLE_CLIENT_ID,
    CLIENT_SECRET: app.env.AUTH_GOOGLE_CLIENT_SECRET,
  },
});

export default app;
