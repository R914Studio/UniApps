import { ConvexAuthProvider } from "@convex-dev/auth/react";
import { ConvexReactClient, useConvexAuth } from "convex/react";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { BrowserRouter, Route, Routes } from "react-router-dom";
import { api } from "../../Backend/convex/_generated/api";
import { AcademyPage } from "../../Shared/src/AcademyPage";
import { AuthScreen } from "../../Shared/src/AuthScreen";
import { Home } from "../../Shared/src/Home";
import { I18nProvider } from "../../Shared/src/i18n";
import { TopBar } from "../../Shared/src/TopBar";
import { Mark } from "../../Shared/src/ui";
import "../../Shared/src/styles.css";

const convex = new ConvexReactClient(import.meta.env.VITE_CONVEX_URL as string);

function App() {
  const { isLoading, isAuthenticated } = useConvexAuth();
  if (isLoading) return <div className="splash"><Mark size={64} /></div>;
  if (!isAuthenticated) return <AuthScreen />;
  return (
    <BrowserRouter>
      <TopBar />
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/a/:academyId/*" element={<AcademyPage />} />
        <Route path="*" element={<Home />} />
      </Routes>
    </BrowserRouter>
  );
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <ConvexAuthProvider client={convex} api={{ refreshSession: api.auth.refreshSession, signOut: api.auth.signOut, isAuthenticated: api.auth.isAuthenticated }}>
      <I18nProvider>
        <App />
      </I18nProvider>
    </ConvexAuthProvider>
  </StrictMode>,
);
