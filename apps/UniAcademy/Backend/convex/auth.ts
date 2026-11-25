// Sign-in.
//
// Step 1 uses email + password where the email is the account's username
// (Convex Auth's usernamePassword method). It needs no email service, which
// suits building and testing locally.
//
// Before UniAcademy goes online this moves to Convex Auth's emailPassword
// method with Resend (the email is confirmed with a code, and passwords can
// be reset by email), and Google sign-in is added. Until an email is
// confirmed, staff invitations can't be accepted with it (see invites.ts).
import { setupConvexAuth } from "@convex-dev/auth/server";
import { setupUsernamePassword } from "@convex-dev/auth/methods/username-password/server";
import { components, internal } from "./_generated/api";

const auth = setupConvexAuth({ component: components.auth });
export const { signOut, refreshSession, isAuthenticated } = auth;

export const { signUpWithUsernamePassword, signInWithUsernamePassword, changePassword } = setupUsernamePassword(auth, {
  component: components.authPassword,
  usernameComponent: components.authUsername,
}).attachUserCallbacks({
  createUser: internal.users.createUserPassword,
  onSignIn: internal.users.onSignInPassword,
});
