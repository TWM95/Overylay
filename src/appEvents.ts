import { useEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { MouseEvent } from "react";

/** Calls `handler` with each app event of this name while the component is shown. */
export function useAppEvent<T>(name: string, handler: (payload: T) => void) {
  const latest = useRef(handler);
  useEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    const un = listen<T>(name, (e) => latest.current(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, [name]);
}

/** Whether overlay move mode is on now, for a window that just opened. */
export function getMoveMode(): Promise<boolean> {
  return invoke<boolean>("get_overlay_move_mode").catch(() => false);
}

/** Turns overlay move mode off. */
export function stopMoving() {
  invoke("set_overlay_move_mode", { enabled: false }).catch(() => {});
}

/** Puts every overlay window back at its default spot and size. */
export function resetOverlayLayout() {
  invoke("reset_overlay_layout").catch(() => {});
}

/** Starts dragging this window on a left click outside a button. Returns whether it did. */
export function dragWindow(e: MouseEvent): boolean {
  if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return false;
  getCurrentWindow()
    .startDragging()
    .catch(() => {});
  return true;
}

/** Starts resizing this window from its bottom-right corner. */
export function resizeWindow(e: MouseEvent) {
  if (e.button !== 0) return;
  e.stopPropagation();
  getCurrentWindow()
    .startResizeDragging("SouthEast")
    .catch(() => {});
}
