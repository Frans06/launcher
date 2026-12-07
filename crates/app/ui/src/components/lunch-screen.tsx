import { useEffect, useState, type ReactNode } from "react"
import { useForm, useStore } from "@tanstack/react-form"

import { BallotSection } from "@/components/ballot-section"
import { FieldError } from "@/components/field-error"
import { LanaSays, type LanaMood } from "@/components/lana"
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
import {
  useLunchCommand,
  useLunchPending,
  useTodayLunch,
} from "@/hooks/use-lunch"
import type { Member } from "@/hooks/use-session"
import {
  clock,
  FORMATS,
  timeInputValue,
  todayAt,
  type Format,
  type Lunch,
} from "@/lib/api"
import { errorMessage } from "@/lib/query"
import { startLunchSchema, timeLimitSchema } from "@/lib/schemas"

type Props = { member: Member }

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
  const form = useForm({
    defaultValues: { format: "eat_out" as Format, time: "12:30" },
    validators: { onSubmit: startLunchSchema },
    onSubmit: ({ value }) => onStart(value.format, todayAt(value.time)),
  })

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault()
        void form.handleSubmit()
      }}
      className="flex flex-col gap-4"
    >
      <CardContent className="flex flex-col gap-3">
        <p className="text-sm text-muted-foreground">
          Nobody started today&apos;s Lunch yet.
        </p>
        <form.Field name="format">
          {(field) => (
            <div className="flex flex-col gap-1.5">
              <span className="text-sm font-medium">Format</span>
              <FormatChoice
                value={field.state.value}
                disabled={pending}
                onChange={field.handleChange}
              />
            </div>
          )}
        </form.Field>
        <form.Field name="time">
          {(field) => (
            <div className="flex flex-col gap-1.5">
              <Label htmlFor="departure">Departure time</Label>
              <Input
                id="departure"
                type="time"
                required
                value={field.state.value}
                onBlur={field.handleBlur}
                onChange={(event) => field.handleChange(event.target.value)}
              />
              <FieldError errors={field.state.meta.errors} />
            </div>
          )}
        </form.Field>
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
  const form = useForm({
    defaultValues: { time: current === null ? "" : timeInputValue(current) },
    validators: { onSubmit: timeLimitSchema },
    onSubmit: ({ value }) =>
      onSet(value.time === "" ? null : todayAt(value.time)),
  })
  const time = useStore(form.store, (state) => state.values.time)

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault()
        void form.handleSubmit()
      }}
      className="flex items-end gap-2"
    >
      <form.Field name="time">
        {(field) => (
          <div className="flex flex-1 flex-col gap-1.5">
            <Label htmlFor="time-limit">My Time limit (back by)</Label>
            <Input
              id="time-limit"
              type="time"
              min={timeInputValue(lunch.departure_time_ms)}
              value={field.state.value}
              onBlur={field.handleBlur}
              onChange={(event) => field.handleChange(event.target.value)}
            />
            <FieldError errors={field.state.meta.errors} />
          </div>
        )}
      </form.Field>
      <Button type="submit" variant="outline" disabled={pending}>
        {time === "" ? "Clear" : "Save"}
      </Button>
    </form>
  )
}

/** The current time, refreshed every `everyMs`. */
function useNow(everyMs: number): number {
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), everyMs)
    return () => window.clearInterval(timer)
  }, [everyMs])
  return now
}

/** The hour before voting closes, as Lana's begging gets worse. */
const BEGGING_WINDOW_MS = 60 * 60_000

const BEGGING_LEVELS: [number, string][] = [
  [0.25, "Polite sit"],
  [0.6, "Puppy eyes"],
  [0.9, "Full drool"],
  [Infinity, "Howling"],
]

function BeggingMeter({ closesAtMs }: { closesAtMs: number }) {
  const now = useNow(30_000)
  const left = Math.max(0, closesAtMs - now)
  const level = Math.min(1, Math.max(0, 1 - left / BEGGING_WINDOW_MS))
  const name = BEGGING_LEVELS.find(([upTo]) => level <= upTo)?.[1] ?? "Howling"
  const minutes = Math.ceil(left / 60_000)
  return (
    <div className="flex flex-col gap-1">
      <div className="flex justify-between text-xs font-extrabold">
        <span>BEGGING LEVEL</span>
        <span>
          {name} · {minutes} min to vote
        </span>
      </div>
      <div
        role="meter"
        aria-label="Begging level"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round(level * 100)}
        aria-valuetext={name}
        className="h-3 overflow-hidden rounded-full border-2 border-foreground bg-card"
      >
        <div
          className="h-full bg-treat transition-[width]"
          style={{ width: `${level * 100}%` }}
        />
      </div>
    </div>
  )
}

/** Lana's mood and line for the state of today's Lunch. */
function lanaFor(lunch: Lunch | null, loaded: boolean): [LanaMood, ReactNode] {
  if (!loaded) return ["waiting", null]
  if (!lunch)
    return ["asleep", "Lana is napping. Start today's Lunch to wake her up."]
  if (lunch.status === "open")
    return [
      "hungry",
      `Lana has started drooling. Vote before ${clock(lunch.voting_closes_at_ms)}.`,
    ]
  if (!lunch.winner)
    return ["sad", "No walkies today. Lana is eating her own kibble."]
  return lunch.format === "eat_out"
    ? ["happy", `Walkies! Lana is ready for ${lunch.winner.name}.`]
    : ["happy", `Lana is guarding the door for ${lunch.winner.name}.`]
}

/** Today's Lunch: start it, join it, set a Time limit and see who is coming. */
export function LunchScreen({ member }: Props) {
  const today = useTodayLunch()
  const lunchCommand = useLunchCommand()
  const pending = useLunchPending()
  const send = lunchCommand.mutate
  const failure = lunchCommand.error ?? today.error
  const error = failure ? errorMessage(failure) : null

  const lunch = today.data?.lunch ?? null
  const me = lunch?.attendees.find(
    (attendee) => attendee.member_id === member.id
  )
  const open = lunch?.status === "open"
  const [mood, line] = lanaFor(lunch, today.data !== undefined)

  return (
    <div className="flex w-full flex-col gap-3">
      <LanaSays mood={mood} size={88}>
        {line}
      </LanaSays>
      {lunch && open && <BeggingMeter closesAtMs={lunch.voting_closes_at_ms} />}
      <Card className="w-full">
        <CardHeader>
          <CardTitle>Today&apos;s Lunch</CardTitle>
          <CardDescription>
            {lunch
              ? `${formatLabel(lunch.format)}, leaving at ${clock(lunch.departure_time_ms)}. Started by ${lunch.started_by_name}.`
              : (today.data?.date ?? "…")}
          </CardDescription>
          {lunch && (
            <CardAction>
              <Badge variant={open ? "default" : "secondary"}>
                {open ? "Open" : "Closed"}
              </Badge>
            </CardAction>
          )}
        </CardHeader>
        {today.isPending && !error && (
          <CardContent className="text-sm text-muted-foreground">
            Loading…
          </CardContent>
        )}
        {today.data && !lunch && (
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
            {open && <BallotSection lunch={lunch} member={member} />}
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
    </div>
  )
}
