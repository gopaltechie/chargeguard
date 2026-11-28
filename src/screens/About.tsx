import { useEffect, useState } from "react";
import { Logo } from "../components/Icon";
import { api, type AppInfo } from "../lib/api";

export function About() {
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => {});
  }, []);

  return (
    <section aria-labelledby="page-title">
      <h1 id="page-title">About</h1>
      <div className="card about">
        <Logo size={64} />
        <div>
          <h2>ChargeGuard</h2>
          <p className="muted">{info ? `Version ${info.version}` : " "}</p>
          <p>Charge Smart. Unplug on Time. Stay Powered.</p>
        </div>
      </div>
      <div className="card">
        <h2>Why ChargeGuard?</h2>
        <ul className="list">
          <li>Simple and distraction-free.</li>
          <li>Helps keep healthy charging habits.</li>
          <li>Lightweight and Rust-powered: no window is open while it watches your battery.</li>
          <li>No cloud account and no network: your settings stay on this PC.</li>
        </ul>
        {info && (
          <p className="muted">
            Settings file: <code>{info.settingsPath}</code>
          </p>
        )}
      </div>
    </section>
  );
}
