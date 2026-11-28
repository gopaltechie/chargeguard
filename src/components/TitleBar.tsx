import { api } from "../lib/api";
import { Icon, Logo } from "./Icon";

/** The window has no native title bar: this one drags the window and holds its buttons. */
export function TitleBar() {
  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar__brand">
        <Logo size={48} />
        <div>
          <div className="titlebar__name">ChargeGuard</div>
          <div className="titlebar__sub">Battery Reminder (Tauri + Rust)</div>
        </div>
      </div>
      <div className="titlebar__buttons">
        <button type="button" aria-label="Minimize" onClick={() => void api.winMinimize()}>
          <Icon name="minimize" size={18} />
        </button>
        <button type="button" aria-label="Maximize" onClick={() => void api.winToggleMaximize()}>
          <Icon name="maximize" size={16} />
        </button>
        <button type="button" aria-label="Close" className="titlebar__close" onClick={() => void api.winClose()}>
          <Icon name="close" size={18} />
        </button>
      </div>
    </header>
  );
}
