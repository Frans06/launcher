import { useCallback, useEffect, useState, type FormEvent } from "react"
import { listen } from "@tauri-apps/api/event"

import { BallotSection } from "@/components/ballot-section"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import type { Member } from "@/hooks/use-session"
import {
  clock,
  command,
  errorMessage,
  FORMATS,
  timeInputValue,
  todayAt,
  type Format,
  type Lunch,
  type LunchCommand,
  type LunchEvent,
  type TodayLunch,
} from "@/lib/api"

type Props = { member: Member; onSignedOut: () => void }

function formatLabel(format: Format): string {
  return FORMATS.find(({ value }) => value === format)?.label ?? format
}

function FormatChoice({
  value,
  disabled,
  onChange,
}: {
  value: Format
  disabled: boolean
  onChange: (format: Format) => void
}) {
  return (
    <div className="flex gap-2" role="radiogroup" aria-label="Format">
      {FORMATS.map((option) => (
        <Button
          key={option.value}
          type="button"
          role="radio"
          aria-checked={value === option.value}
          variant={value === option.value ? "default" : "outline"}
          size="sm"
          disabled={disabled}
          onClick={() => onChange(option.value)}
        >
          {option.label}
        </Button>
      ))}
    </div>
  )
}

function StartForm({
  pending,
  onStart,
}: {
  pending: boolean
  onStart: (format: Format, departure_time_ms: number) => void
}) {
  const [format, setFormat] = useState<Format>("eat_out")
  const [time, setTime] = useState("12:30")

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    onStart(format, todayAt(time))
  }

  return (
    <form onSubmit={submit} className="flex flex-col gap-4">
      <CardContent className="flex flex-col gap-3">
        <p className="text-sm text-muted-foreground">
          Nobody started today&apos;s Lunch yet.
        </p>
        <div className="flex flex-col gap-1.5">
          <span className="text-sm font-medium">Format</span>
          <FormatChoice
            value={format}
            disabled={pending}
            onChange={setFormat}
          />
        </div>
        <div className="flex flex-col gap-1.5">
          <Label htmlFor="departure">Departure time</Label>
          <Input
            id="departure"
            type="time"
            required
            value={time}
            onChange={(event) => setTime(event.target.value)}
          />
        </div>
      </CardContent>
      <CardFooter>
        <Button type="submit" disabled={pending}>
          Start today&apos;s Lunch
        </Button>
      </CardFooter>
    </form>
  )
}

function TimeLimitForm({
  lunch,
  current,
  pending,
  onSet,
}: {
  lunch: Lunch
  current: number | null
  pending: boolean
  onSet: (time_limit_ms: number | null) => void
}) {
  const [time, setTime] = useState(
    current === null ? "" : timeInputValue(current)
  )

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    onSet(time === "" ? null : todayAt(time))
  }

  return (
    <form onSubmit={submit} className="flex items-end gap-2">
      <div className="flex flex-1 flex-col gap-1.5">
        <Label htmlFor="time-limit">My Time limit (back by)</Label>
        <Input
          id="time-limit"
          type="time"
          min={timeInputValue(lunch.departure_time_ms)}
          value={time}
          onChange={(event) => setTime(event.target.value)}
        />
      </div>
      <Button type="submit" variant="outline" disabled={pending}>
        {time === "" ? "Clear" : "Save"}
      </Button>
    </form>
  )
}

/** Today's Lunch: start it, join it, set a Time limit and see who is coming. */
export function LunchScreen({ member, onSignedOut }: Props) {
  const [today, setToday] = useState<TodayLunch | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const load = useCallback(
    () => command<TodayLunch>("today_lunch", {}, onSignedOut),
    [onSignedOut]
  )

  useEffect(() => {
    let active = true
    load()
      .then((loaded) => {
        if (active) setToday(loaded)
      })
      .catch((failure) => {
        if (active) setError(errorMessage(failure))
      })
    // Counts Lunch events, so a reload that started before the latest event drops its
    // older answer.
    let events = 0
    const unlisten = listen<LunchEvent>("lunch-event", ({ payload }) => {
      events += 1
      if (payload.type === "unknown") return
      setToday((current) =>
        current && current.date === payload.lunch.date
          ? { ...current, lunch: payload.lunch }
          : current
      )
    })
    // A new events connection may follow a sleep or a network drop: reload what changed.
    const unlistenReconnected = listen("lunch-reconnected", () => {
      const eventsBefore = events
      load()
        .then((loaded) => {
          if (!active || events !== eventsBefore) return
          setToday(loaded)
          setError(null)
        })
        .catch((failure) => {
          if (active) setError(errorMessage(failure))
        })
    })
    return () => {
      active = false
      unlisten.then((stop) => stop())
      unlistenReconnected.then((stop) => stop())
    }
  }, [load])

  async function send(lunchCommand: LunchCommand) {
    setPending(true)
    setError(null)
    try {
      setToday(
        await command<TodayLunch>(
          "lunch_command",
          { command: lunchCommand },
          onSignedOut
        )
      )
    } catch (failure) {
      setError(errorMessage(failure))
      load()
        .then(setToday)
        .catch(() => {})
    } finally {
      setPending(false)
    }
  }

  const lunch = today?.lunch ?? null
  const me = lunch?.attendees.find(
    (attendee) => attendee.member_id === member.id
  )
  const open = lunch?.status === "open"

  return (
    <Card className="w-full">
      <CardHeader>
        <CardTitle>Today&apos;s Lunch</CardTitle>
        <CardDescription>
          {lunch
            ? `${formatLabel(lunch.format)}, leaving at ${clock(lunch.departure_time_ms)}. Started by ${lunch.started_by_name}.`
            : (today?.date ?? "…")}
        </CardDescription>
        {lunch && (
          <CardAction>
            <Badge variant={open ? "default" : "secondary"}>
              {open ? "Open" : "Closed"}
            </Badge>
          </CardAction>
        )}
      </CardHeader>
      {today === null && !error && (
        <CardContent className="text-sm text-muted-foreground">
          Loading…
        </CardContent>
      )}
      {today && !lunch && (
        <StartForm
          pending={pending}
          onStart={(format, departure_time_ms) =>
            send({ type: "start_lunch", format, departure_time_ms })
          }
        />
      )}
      {lunch && (
        <CardContent className="flex flex-col gap-4">
          {open ? (
            <p className="text-sm text-muted-foreground">
              Voting closes at {clock(lunch.voting_closes_at_ms)}.
            </p>
          ) : (
            <div role="status" className="flex flex-col gap-0.5">
              <span className="text-sm font-medium">Result</span>
              <span>
                {lunch.winner
                  ? lunch.winner.name
                  : "No winner: no Place got an approval."}
              </span>
            </div>
          )}
          {open && (
            <div className="flex flex-col gap-1.5">
              <span className="text-sm font-medium">Format</span>
              <FormatChoice
                value={lunch.format}
                disabled={pending || lunch.format_locked}
                onChange={(format) => send({ type: "set_format", format })}
              />
              {lunch.format_locked && (
                <p className="text-sm text-muted-foreground">
                  Locked: someone already voted.
                </p>
              )}
            </div>
          )}
          <div className="flex flex-col gap-1.5">
            <span className="text-sm font-medium">
              Attendees ({lunch.attendees.length})
            </span>
            {lunch.attendees.length === 0 && (
              <p className="text-sm text-muted-foreground">
                Nobody joined yet.
              </p>
            )}
            <ul className="flex flex-col gap-1">
              {lunch.attendees.map((attendee) => (
                <li
                  key={attendee.member_id}
                  className="flex justify-between text-sm"
                >
                  <span>
                    {attendee.member_id === member.id ? "You" : attendee.name}
                  </span>
                  {attendee.time_limit_ms !== null && (
                    <span className="text-muted-foreground">
                      back by {clock(attendee.time_limit_ms)}
                    </span>
                  )}
                </li>
              ))}
            </ul>
          </div>
          {open && (
            <BallotSection
              lunch={lunch}
              member={member}
              pending={pending}
              onVote={(approved_place_ids) =>
                send({ type: "cast_vote", approved_place_ids })
              }
              onSignedOut={onSignedOut}
            />
          )}
          {open && !me && (
            <Button disabled={pending} onClick={() => send({ type: "join" })}>
              Join
            </Button>
          )}
          {open && me && (
            <TimeLimitForm
              key={me.time_limit_ms ?? "none"}
              lunch={lunch}
              current={me.time_limit_ms}
              pending={pending}
              onSet={(time_limit_ms) =>
                send({ type: "set_time_limit", time_limit_ms })
              }
            />
          )}
        </CardContent>
      )}
      {error && (
        <CardContent>
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        </CardContent>
      )}
    </Card>
  )
}
