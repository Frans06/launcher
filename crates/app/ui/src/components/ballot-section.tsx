import { useEffect, useState } from "react"

import { Badge } from "@/components/ui/badge"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import type { Member } from "@/hooks/use-session"
import {
  command,
  errorMessage,
  SERVICES,
  type Ballot,
  type Lunch,
} from "@/lib/api"

const REFRESH_MS = 30_000

type Props = { lunch: Lunch; member: Member; onSignedOut: () => void }

function serviceLabels(services: string[]): string {
  return services
    .map(
      (service) =>
        SERVICES.find(({ value }) => value === service)?.label ?? service
    )
    .join(", ")
}

/** Today's ballot in rank order, with a Walk time filter for this member only. */
export function BallotSection({ lunch, member, onSignedOut }: Props) {
  const [ballot, setBallot] = useState<Ballot | null>(null)
  const [maxWalk, setMaxWalk] = useState("")
  const [error, setError] = useState<string | null>(null)

  const max = /^\d+$/.test(maxWalk) ? Number(maxWalk) : null
  const filterInvalid = maxWalk !== "" && max === null

  useEffect(() => {
    let active = true
    const load = () =>
      command<Ballot>("today_ballot", { maxWalkMinutes: max }, onSignedOut)
        .then((loaded) => {
          if (!active) return
          setBallot(loaded)
          setError(null)
        })
        .catch((failure) => {
          if (active) setError(errorMessage(failure))
        })
    load()
    // Restrictions and Nominations change without a Lunch event: reload now and then.
    const timer = window.setInterval(load, REFRESH_MS)
    window.addEventListener("focus", load)
    return () => {
      active = false
      window.clearInterval(timer)
      window.removeEventListener("focus", load)
    }
  }, [lunch, max, onSignedOut])

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-end justify-between gap-2">
        <span className="text-sm font-medium">Ballot</span>
        <div className="flex items-center gap-1.5">
          <Label htmlFor="max-walk" className="text-sm text-muted-foreground">
            Max walk (min)
          </Label>
          <Input
            id="max-walk"
            type="number"
            min={0}
            className="w-20"
            placeholder="Any"
            value={maxWalk}
            step={1}
            aria-invalid={filterInvalid}
            onChange={(event) => setMaxWalk(event.target.value)}
          />
        </div>
      </div>
      {filterInvalid && (
        <p className="text-sm text-muted-foreground">
          Type a whole number of minutes. Showing every Candidate.
        </p>
      )}
      {ballot?.candidates.length === 0 && (
        <p className="text-sm text-muted-foreground">
          {max === null
            ? "No Candidates. Nominate a Place that serves every Attendee's Restrictions and fits the Format."
            : "No Candidates within that Walk time."}
        </p>
      )}
      <ul className="flex flex-col divide-y">
        {ballot?.candidates.map((candidate) => {
          const flaggedForMe = candidate.flagged_for.some(
            (attendee) => attendee.member_id === member.id
          )
          return (
            <li key={candidate.place.id} className="flex flex-col gap-1 py-2">
              <div className="flex items-center justify-between gap-2">
                <span className="truncate font-medium">
                  {candidate.place.name}
                </span>
                {candidate.source === "recent_winner" && (
                  <Badge variant="outline">Recent winner</Badge>
                )}
              </div>
              <span className="text-sm text-muted-foreground">
                {candidate.place.walk_minutes} min walk ·{" "}
                {serviceLabels(candidate.place.services)}
              </span>
              {candidate.flagged_for.length > 0 && (
                <span
                  className={
                    flaggedForMe
                      ? "text-sm text-destructive"
                      : "text-sm text-amber-600"
                  }
                >
                  Not back in time for{" "}
                  {candidate.flagged_for
                    .map((attendee) =>
                      attendee.member_id === member.id ? "you" : attendee.name
                    )
                    .join(", ")}
                </span>
              )}
            </li>
          )
        })}
      </ul>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </div>
  )
}
