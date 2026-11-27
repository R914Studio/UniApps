// Sign in / create account: with Google (when the backend has it set up), or with email and password.
import { useSignInWithUsernamePassword, useSignUpWithUsernamePassword } from "@convex-dev/auth/methods/username-password/react";
import { useSignInWithGoogle, useOauth } from "@convex-dev/auth/methods/google/react";
import { useConvex, useMutation } from "convex/react";
import { useEffect, useState } from "react";
import { api } from "../../Backend/convex/_generated/api";
import { useI18n } from "./i18n";
import { Button, Field, Mark, useErrorText } from "./ui";

export function AuthScreen() {
  const { t, lang, setLang } = useI18n();
  const errorText = useErrorText();
  const { signIn, pending: signingIn } = useSignInWithUsernamePassword(api.auth);
  const { signUp, pending: signingUp } = useSignUpWithUsernamePassword(api.auth);
  const updateProfile = useMutation(api.users.updateProfile);
  // Asked once, not subscribed to: a backend from before Google sign-in doesn't
  // have this query, and the page should still work there (without Google).
  const convex = useConvex();
  const [options, setOptions] = useState<{ google: boolean } | null>(null);
  useEffect(() => {
    convex.query(api.users.signInOptions, {}).then(setOptions, () => setOptions({ google: false }));
  }, [convex]);
  const { signIn: signInWithGoogle } = useSignInWithGoogle(api.auth);
  const { flowError } = useOauth();
  const [leaving, setLeaving] = useState(false);
  const [mode, setMode] = useState<"in" | "up">("in");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const busy = signingIn || signingUp || leaving;
  // A Google sign-in that failed after coming back from Google.
  const googleError = flowError ? (flowError.error === "ACCESS_DENIED" ? t("googleCancelled") : flowError.error === "EXPIRED" ? t("googleExpired") : t("googleFailed")) : "";

  const google = async () => {
    setError("");
    setLeaving(true);
    const result = await signInWithGoogle();
    // On success the page goes to Google; only a failure to start comes back here.
    if (result.status === "error") {
      setLeaving(false);
      setError(t("googleFailed"));
    }
  };

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    const username = email.trim().toLowerCase();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(username)) {
      setError(t("err_BAD_EMAIL"));
      return;
    }
    let result;
    try {
      result = mode === "in" ? await signIn({ username, password }) : await signUp({ username, password });
    } catch (err) {
      setError(errorText(err));
      return;
    }
    if (result.status !== "complete") {
      setError(errorText(result.userError));
      return;
    }
    if (mode === "up") await updateProfile({ name: name.trim(), language: lang }).catch(() => {});
  };

  return (
    <div className="auth">
      <div className="auth-box">
        <div className="auth-brand">
          <Mark size={56} />
          <div>
            <div className="wordmark">
              <span className="gold">Uni</span>Academy
            </div>
            <div className="muted">{t("tagline")}</div>
          </div>
        </div>
        <form onSubmit={submit} className="stack">
          <h1>{mode === "in" ? t("signIn") : t("signUp")}</h1>
          {options?.google && (
            <>
              <button type="button" className="btn google-button" onClick={google} disabled={busy}>
                <GoogleLogo />
                {t("continueWithGoogle")}
              </button>
              {googleError && <div className="error">{googleError}</div>}
              <div className="or-line">
                <span>{t("orWithEmail")}</span>
              </div>
            </>
          )}
          {mode === "up" && (
            <Field label={t("yourName")}>
              <input value={name} onChange={(e) => setName(e.target.value)} autoComplete="name" required maxLength={80} />
            </Field>
          )}
          <Field label={t("email")}>
            <input id="username" name="username" type="email" dir="ltr" value={email} onChange={(e) => setEmail(e.target.value)} autoComplete="username" required />
          </Field>
          <Field label={t("password")} hint={mode === "up" ? t("passwordHint") : undefined}>
            <input
              id="password"
              name="password"
              type="password"
              dir="ltr"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              autoComplete={mode === "in" ? "current-password" : "new-password"}
              required
            />
          </Field>
          {error && <div className="error">{error}</div>}
          <Button kind="primary" type="submit" disabled={busy}>
            {busy ? t("working") : mode === "in" ? t("signIn") : t("signUp")}
          </Button>
          <div className="auth-switch">
            {mode === "in" ? t("noAccount") : t("haveAccount")}{" "}
            <button type="button" className="link" onClick={() => { setMode(mode === "in" ? "up" : "in"); setError(""); }}>
              {mode === "in" ? t("signUp") : t("signIn")}
            </button>
          </div>
        </form>
        <button className="link lang-switch" onClick={() => setLang(lang === "en" ? "ar" : "en")}>
          {t("language")}
        </button>
      </div>
    </div>
  );
}

/** Google's "G", in its own colours (as Google asks sign-in buttons to show it). */
function GoogleLogo() {
  return (
    <svg width="18" height="18" viewBox="0 0 48 48" aria-hidden="true">
      <path fill="#EA4335" d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z" />
      <path fill="#4285F4" d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z" />
      <path fill="#FBBC05" d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z" />
      <path fill="#34A853" d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z" />
    </svg>
  );
}
