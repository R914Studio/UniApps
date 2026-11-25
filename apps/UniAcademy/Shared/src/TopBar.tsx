// The app's navigation.
// Inside an academy, on wide screens: a side menu on the reading side (left
// in English, right in Arabic) in the academy's colours, with UniAcademy at
// the top, the academy's logo and name (they open the overview), its
// sections, and at the bottom the language, My academies and Sign out. There
// is no bar at the top, so the page gets the whole height.
// On phones: a slim bar with ☰ at the reading side; the same menu slides in
// from that side.
// Outside an academy (My academies): a slim bar with UniAcademy.
import { useAuthActions } from "@convex-dev/auth/react";
import { useMutation, useQuery } from "convex/react";
import { useEffect, useState } from "react";
import { Link, NavLink, useLocation, useMatch } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import type { Id } from "../../Backend/convex/_generated/dataModel";
import { MENU_TABS, SOON, tabPath } from "./AcademyPage";
import { useI18n, type Key } from "./i18n";
import { useAcademyTheme } from "./theme";
import { Mark } from "./ui";

function Wordmark() {
  return (
    <span className="wordmark small">
      <span className="gold">Uni</span>Academy
    </span>
  );
}

export function TopBar() {
  const { t, lang, setLang } = useI18n();
  const me = useQuery(api.users.me);
  const { signOut } = useAuthActions();
  const updateProfile = useMutation(api.users.updateProfile);
  const [open, setOpen] = useState(false);
  const location = useLocation();
  const inAcademy = useMatch("/a/:academyId/*");
  const academyId = inAcademy?.params.academyId as Id<"academies"> | undefined;
  const academy = useQuery(api.academies.get, academyId ? { academyId } : "skip");

  // The language follows you between devices.
  useEffect(() => {
    if (me?.language && me.language !== lang) setLang(me.language);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [me?.language]);
  // Going somewhere closes the menu.
  useEffect(() => setOpen(false), [location.pathname]);
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", onKey);
    document.body.classList.add("no-scroll");
    return () => {
      window.removeEventListener("keydown", onKey);
      document.body.classList.remove("no-scroll");
    };
  }, [open]);
  // Inside an academy the page makes room for the side menu.
  useEffect(() => {
    document.body.classList.toggle("has-sidebar", !!academyId);
    return () => document.body.classList.remove("has-sidebar");
  }, [academyId]);

  const switchLang = () => {
    const next = lang === "en" ? "ar" : "en";
    setLang(next);
    updateProfile({ language: next }).catch(() => {});
  };
  const who = me?.name || me?.email || "";
  // The section shown, from the address (/a/<id>/<section>/…).
  const section = (location.pathname.split("/")[3] || "overview") as (typeof MENU_TABS)[number] | "overview";
  // The academy's colours and look apply to the whole page.
  useAcademyTheme(academy);

  const academyLink = academyId && academy && (
    <Link to={tabPath(academyId, "overview")} className="bar-academy" title={t("overview")}>
      {academy.logoUrl ? <img src={academy.logoUrl} alt="" className="bar-logo" /> : <span className="bar-logo placeholder">{academy.name.slice(0, 1)}</span>}
      <span className="bar-names">
        <span className="bar-name">{academy.name}</span>
        <span className="bar-sub">
          {t(`sport_${academy.sport}` as Key)} · {t(`role_${academy.role}` as Key)}
        </span>
      </span>
    </Link>
  );
  const menuButton = (
    <button className="menu-button" aria-label={t("menu")} aria-expanded={open} onClick={() => setOpen(true)}>
      <span />
      <span />
      <span />
    </button>
  );

  return (
    <>
      {academyId ? (
        <>
          {/* Wide screens: the side menu. */}
          <aside className="sidebar" aria-label={t("menu")}>
            <Link to="/" className="brand side-brand" title={t("myAcademies")}>
              <Mark size={26} />
              <Wordmark />
            </Link>
            {academyLink}
            <nav className="side-nav">
              {academy &&
                MENU_TABS.map((x) => (
                  <NavLink key={x} to={tabPath(academyId, x)} className={({ isActive }) => `side-item ${isActive ? "active" : ""} ${SOON.includes(x) ? "soon" : ""}`}>
                    {t(x as Key)}
                  </NavLink>
                ))}
            </nav>
            <div className="grow" />
            <div className="side-foot">
              <div className="side-me ellipsis" title={me?.email ?? ""}>
                {who}
              </div>
              <button className="side-item" onClick={switchLang}>
                {t("language")}
              </button>
              <Link to="/" className="side-item">
                {t("myAcademies")}
              </Link>
              <button className="side-item" onClick={() => void signOut()}>
                {t("signOut")}
              </button>
            </div>
          </aside>
          {/* Phones: a slim bar, with ☰ on the reading side. */}
          <header className="topbar in-academy phone-bar">
            {menuButton}
            {academy && (
              <Link to={tabPath(academyId, "overview")} className="bar-academy" title={t("overview")}>
                {academy.logoUrl ? <img src={academy.logoUrl} alt="" className="bar-logo" /> : <span className="bar-logo placeholder">{academy.name.slice(0, 1)}</span>}
                <span className="bar-names">
                  <span className="bar-name">{academy.name}</span>
                  <span className="bar-sub">{t(section as Key)}</span>
                </span>
              </Link>
            )}
          </header>
        </>
      ) : (
        <header className="topbar">
          {menuButton}
          <Link to="/" className="brand" title={t("myAcademies")}>
            <Mark size={32} />
            <Wordmark />
          </Link>
          <div className="grow" />
          <div className="topbar-wide">
            <button className="link" onClick={switchLang}>
              {t("language")}
            </button>
            <span className="muted small me">{who}</span>
            <button className="btn btn-plain" onClick={() => void signOut()} title={who}>
              {t("signOut")}
            </button>
          </div>
        </header>
      )}

      <div className={`drawer-backdrop ${open ? "open" : ""}`} onClick={() => setOpen(false)} aria-hidden={!open} />
      <nav className={`drawer ${open ? "open" : ""}`} aria-hidden={!open} aria-label={t("menu")}>
        <div className="drawer-brand">
          <Mark size={26} />
          <Wordmark />
          <div className="grow" />
          <button className="drawer-close" aria-label={t("close")} onClick={() => setOpen(false)}>
            ✕
          </button>
        </div>
        <div className="drawer-head">
          <div className="avatar">{who.slice(0, 1).toUpperCase()}</div>
          <div className="list-main">
            <div className="ellipsis">{me?.name || ""}</div>
            <div className="muted small ellipsis" dir="ltr">
              {me?.email}
            </div>
          </div>
        </div>

        {academyId && academy && (
          <div className="drawer-section">
            <NavLink to={tabPath(academyId, "overview")} end className="drawer-title">
              {academy.name}
            </NavLink>
            {MENU_TABS.map((x) => (
              <NavLink key={x} to={tabPath(academyId, x)} className={`drawer-item sub ${SOON.includes(x) ? "soon" : ""}`}>
                {t(x as Key)}
              </NavLink>
            ))}
          </div>
        )}

        <div className="grow" />
        <button className="drawer-item" onClick={switchLang}>
          {t("language")}
        </button>
        <NavLink to="/" end className="drawer-item">
          {t("myAcademies")}
        </NavLink>
        <button className="drawer-item danger-text" onClick={() => void signOut()}>
          {t("signOut")}
        </button>
      </nav>
    </>
  );
}
