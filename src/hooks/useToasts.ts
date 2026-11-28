import { useEffect, useState } from "react";
import { api, type Toast } from "../lib/api";
import { useTauriEvent } from "./useTauriEvent";

/** The cards Rust wants on screen. The window itself is sized and placed by Rust. */
export function useToasts(): Toast[] {
  const [toasts, setToasts] = useState<Toast[]>([]);
  useEffect(() => {
    api.toastList().then(setToasts).catch(() => {});
  }, []);
  useTauriEvent<Toast[]>("toasts:changed", setToasts);
  return toasts;
}
