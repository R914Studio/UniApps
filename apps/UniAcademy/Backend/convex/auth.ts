// Sign-in.
//
// Step 1 uses email + password where the email is the account's username
// (Convex Auth's usernamePassword method). It needs no email service, which
// suits building and testing locally.
//
// Google sign-in too: Google confirms the email, so those accounts can
// accept staff invitations. A Google account whose email matches an existing
// account signs in to that account (users.ts explains how).
//
// Later the password method moves to Convex Auth's emailPassword method with
// Resend (the email is confirmed with a code, and passwords can be reset by
// email). Until an email is confirmed, staff invitations can't be accepted
// with it (see staff.ts).
import { setupConvexAuth } from "@convex-dev/auth/server";
import { setupUsernamePassword } from "@convex-dev/auth/methods/username-password/server";
import { setupGoogle } from "@convex-dev/auth/methods/google/server";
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

/** The web pages Google may send people back to (this PC: local and online; the hosted page is added when it exists). */
const WEB_ORIGINS = ["http://localhost:5280", "http://localhost:5281", "http://127.0.0.1:5280", "http://127.0.0.1:5281"];

export const { startSignInWithGoogle, completeSignInWithGoogle } = setupGoogle(auth, {
  component: components.authGoogle,
  allowedRedirectOrigins: WEB_ORIGINS,
}).attachUserCallbacks({
  createUser: internal.users.createUserGoogle,
  onSignIn: internal.users.onSignInGoogle,
});
