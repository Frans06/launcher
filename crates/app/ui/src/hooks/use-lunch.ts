import { useEffect } from "react"
import {
  useIsMutating,
  useMutation,
  useQuery,
  useQueryClient,
  type QueryClient,
} from "@tanstack/react-query"
import { listen } from "@tauri-apps/api/event"

import type { LunchCommand, LunchEvent, TodayLunch } from "@/lib/api"
import { command, keys } from "@/lib/query"

const LUNCH_COMMAND = ["lunch-command"]

/**
 * Replaces the cached Lunch. A load still in flight is cancelled first, so its older
 * answer never overwrites `today`.
 */
async function writeLunch(client: QueryClient, today: TodayLunch) {
  await client.cancelQueries({ queryKey: keys.lunch })
  client.setQueryData(keys.lunch, today)
}

/**
 * Today's Lunch, kept current by the `lunch-event` stream and reloaded on
 * `lunch-reconnected`. Mount it once, in the screen that shows the Lunch.
 */
export function useTodayLunch() {
  const client = useQueryClient()
  const today = useQuery({
    queryKey: keys.lunch,
    queryFn: () => command<TodayLunch>("today_lunch"),
  })

  useEffect(() => {
    const unlisten = listen<LunchEvent>("lunch-event", ({ payload }) => {
      if (payload.type === "unknown") return
      const current = client.getQueryData<TodayLunch>(keys.lunch)
      if (current?.date !== payload.lunch.date) return
      void writeLunch(client, { ...current, lunch: payload.lunch })
    })
    const unlistenReconnected = listen("lunch-reconnected", () => {
      void client.invalidateQueries({ queryKey: keys.lunch })
    })
    return () => {
      unlisten.then((stop) => stop())
      unlistenReconnected.then((stop) => stop())
    }
  }, [client])

  return today
}

/**
 * Sends a `LunchCommand` and caches the Lunch it answers with. A refused command reloads
 * the Lunch. `onMutate` runs before the command is sent and `onSettled` after it answers.
 */
export function useLunchCommand(
  options: {
    onMutate?: (lunchCommand: LunchCommand) => Promise<void> | void
    onSettled?: () => Promise<void> | void
  } = {}
) {
  const client = useQueryClient()
  return useMutation({
    mutationKey: LUNCH_COMMAND,
    mutationFn: (lunchCommand: LunchCommand) =>
      command<TodayLunch>("lunch_command", { command: lunchCommand }),
    onMutate: options.onMutate,
    onSuccess: (today) => writeLunch(client, today),
    onError: () => client.invalidateQueries({ queryKey: keys.lunch }),
    onSettled: options.onSettled,
  })
}

/** True while any `LunchCommand` is on its way. */
export function useLunchPending(): boolean {
  return useIsMutating({ mutationKey: LUNCH_COMMAND }) > 0
}
