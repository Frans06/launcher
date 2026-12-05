import { useEffect, useState } from "react"
import { invoke } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"

/** Mirrors `ServerStatus` returned by the Rust `server_status` command. */
export type ServerStatus = {
  server_url: string
  reachable: boolean
  server_time_ms: number | null
  error: string | null
}

const POLL_MS = 5000

/**
 * Polls the `server_status` command while the window is visible, and refreshes when the
 * window gains focus. A hidden tray window sends no requests. An answer older than the
 * newest one already shown is dropped. `null` until the first answer.
 */
export function useServerStatus(): ServerStatus | null {
  const [status, setStatus] = useState<ServerStatus | null>(null)

  useEffect(() => {
    let active = true
    let lastSent = 0
    let lastApplied = 0
    const appWindow = getCurrentWindow()

    const refresh = async () => {
      const sequence = ++lastSent
      const next = await invoke<ServerStatus>("server_status")
      if (!active || sequence < lastApplied) return
      lastApplied = sequence
      setStatus(next)
    }
    const refreshIfVisible = async () => {
      if (await appWindow.isVisible()) await refresh()
    }

    refreshIfVisible()
    const timer = setInterval(refreshIfVisible, POLL_MS)
    const unlistenFocus = appWindow.onFocusChanged(({ payload: focused }) => {
      if (focused) refresh()
    })

    return () => {
      active = false
      clearInterval(timer)
      unlistenFocus.then((unlisten) => unlisten())
    }
  }, [])

  return status
}
