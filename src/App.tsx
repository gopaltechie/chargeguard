import { useCallback, useEffect, useState } from "react";
import { Icon } from "./components/Icon";
import { TitleBar } from "./components/TitleBar";
import { useBattery } from "./hooks/useBattery";
import { useSettings } from "./hooks/useSettings";
import { useTauriEvent } from "./hooks/useTauriEvent";
import { api } from "./lib/api";
import { About } from "./screens/About";
import { General } from "./screens/General";
import { Notifications } from "./screens/Notifications";
import { Startup } from "./screens/Startup";

type Page = "general" | "notifications" | "startup" | "about";

const PAGES: { id: Page; label: string; icon: string }[] = [
  { id: "general", label: "General", icon: "gear" },
  { id: "notifications", label: "Notifications", icon: "bell" },
  { id: "startup", label: "Startup", icon: "power" },
  { id: "about", label: "About", icon: "info" },
];

function isPage(v: string | null): v is Page {
  return PAGES.some((p) => p.id === v);
}

export default function App() {
  const [page, setPage] = useState<Page>("general");
  const { settings, error, update } = useSettings();
  const { status, checkNow } = useBattery();

  // The tray can ask for a page ("About"), before the window exists or while it is open.
  const takeNav = useCallback(() => {
    api
      .navTake()
      .then((p) => isPage(p) && setPage(p))
      .catch(() => {});
  }, []);
  useEffect(takeNav, [takeNav]);
  useTauriEvent("nav", takeNav);

  return (
    <div className="shell">
      <TitleBar />
      <div className="shell__body">
        <nav className="nav" aria-label="Settings">
          {PAGES.map((p) => (
            <button
              key={p.id}
              type="button"
              className="nav__item"
              aria-current={page === p.id ? "page" : undefined}
              onClick={() => setPage(p.id)}
            >
              <Icon name={p.icon} size={20} />
              {p.label}
            </button>
          ))}
        </nav>
        <main className="content">
          {page === "startup" && <Startup />}
          {page === "about" && <About />}
          {settings && page === "general" && (
            <General settings={settings} status={status} error={error} update={update} checkNow={checkNow} />
          )}
          {settings && page === "notifications" && (
            <Notifications settings={settings} error={error} update={update} />
          )}
          {!settings && page !== "startup" && page !== "about" && (
            <p className={error ? "error" : "muted"} role={error ? "alert" : "status"}>
              {error ?? "Loading your settings..."}
            </p>
          )}
        </main>
      </div>
    </div>
  );
}
