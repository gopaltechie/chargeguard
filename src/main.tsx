import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ToastStack } from "./screens/Toast";
import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/toast.css";

// One bundle, two windows: Rust opens `index.html` (settings) or `index.html?w=toast`
// (reminder cards). To add a window: create it in tauri.conf.json, add its label to
// capabilities/default.json, and route it here.
function Root() {
  const w = new URLSearchParams(window.location.search).get("w");
  // The card window is transparent so the cards can float with rounded corners and a shadow.
  if (w) document.documentElement.classList.add("popup");
  if (w === "toast") return <ToastStack />;
  return <App />;
}

async function start() {
  // Dev only (stripped from production builds): `?mock=app` or `?mock=toast` renders
  // the UI in a plain browser with fake data, for design work without the Rust side.
  const mock = import.meta.env.DEV ? new URLSearchParams(window.location.search).get("mock") : null;
  if (mock) {
    const { installMock } = await import("./dev/mock");
    installMock(mock);
  }
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <Root />
    </React.StrictMode>,
  );
}

void start();
