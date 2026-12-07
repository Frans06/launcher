import { useEffect } from "react"
import { useQuery, useQueryClient } from "@tanstack/react-query"
import { invoke } from "@tauri-apps/api/core"
import { getCurrentWindow } from "@tauri-apps/api/window"

import { keys } from "@/lib/query"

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
 * window gains focus. A hidden tray window sends no requests and keeps the last answer.
 * `null` until the first answer.
 */
export function useServerStatus(): ServerStatus | null {
  const client = useQueryClient()
  const { data } = useQuery({
    queryKey: keys.serverStatus,
    queryFn: async () => {
      const shown = client.getQueryData<ServerStatus>(keys.serverStatus)
      if (shown && !(await getCurrentWindow().isVisible())) return shown
      return invoke<ServerStatus>("server_status")
    },
    refetchInterval: POLL_MS,
  })

  useEffect(() => {
    const unlisten = getCurrentWindow().onFocusChanged(
      ({ payload: focused }) => {
        if (focused) client.invalidateQueries({ queryKey: keys.serverStatus })
      }
    )
    return () => {
      unlisten.then((stop) => stop())
    }
  }, [client])

  return data ?? null
}
