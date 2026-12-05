import { useEffect, useState } from "react"
import { invoke } from "@tauri-apps/api/core"

/** Mirrors `ServerStatus` returned by the Rust `server_status` command. */
export type ServerStatus = {
  server_url: string
  reachable: boolean
  server_time_ms: number | null
  error: string | null
}

const POLL_MS = 5000

/** Polls the `server_status` command. `null` until the first answer arrives. */
export function useServerStatus(): ServerStatus | null {
  const [status, setStatus] = useState<ServerStatus | null>(null)

  useEffect(() => {
    let active = true
    const refresh = () =>
      invoke<ServerStatus>("server_status").then((next) => {
        if (active) setStatus(next)
      })
    refresh()
    const timer = setInterval(refresh, POLL_MS)
    return () => {
      active = false
      clearInterval(timer)
    }
  }, [])

  return status
}
