// Sign in / create account with email and password.
import { useSignInWithUsernamePassword, useSignUpWithUsernamePassword } from "@convex-dev/auth/methods/username-password/react";
import { useMutation } from "convex/react";
import { useState } from "react";
import { api } from "../../Backend/convex/_generated/api";
import { useI18n } from "./i18n";
import { Button, Field, Mark, useErrorText } from "./ui";

export function AuthScreen() {
  const { t, lang, setLang } = useI18n();
  const errorText = useErrorText();
  const { signIn, pending: signingIn } = useSignInWithUsernamePassword(api.auth);
  const { signUp, pending: signingUp } = useSignUpWithUsernamePassword(api.auth);
  const updateProfile = useMutation(api.users.updateProfile);
  const [mode, setMode] = useState<"in" | "up">("in");
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");
  const busy = signingIn || signingUp;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError("");
    const username = email.trim().toLowerCase();
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(username)) {
      setError(t("err_BAD_EMAIL"));
      return;
    }
    const result = mode === "in" ? await signIn({ username, password }) : await signUp({ username, password });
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
