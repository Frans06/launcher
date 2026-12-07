import { useEffect, useRef, useState } from "react"
import { useForm, useStore } from "@tanstack/react-form"
import {
  keepPreviousData,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query"

import { Lana } from "@/components/lana"
import { PlaceMap } from "@/components/place-map"
import { Button } from "@/components/ui/button"
import { Badge } from "@/components/ui/badge"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { useLunchCommand, useLunchPending } from "@/hooks/use-lunch"
import type { Member } from "@/hooks/use-session"
import { SERVICES, type Ballot, type Lunch } from "@/lib/api"
import { command, errorMessage, keys } from "@/lib/query"
import { firstError, walkFilterSchema } from "@/lib/schemas"

/** Restrictions and Nominations change without a Lunch event, so the ballot polls. */
const REFRESH_MS = 30_000

type Props = { lunch: Lunch; member: Member }

function serviceLabels(services: string[]): string {
  return services
    .map(
      (service) =>
        SERVICES.find(({ value }) => value === service)?.label ?? service
    )
    .join(", ")
}

/** `ids` with `id` added when `approved`, removed otherwise. */
function withApproval(ids: string[], id: string, approved: boolean): string[] {
  const rest = ids.filter((other) => other !== id)
  return approved ? [...rest, id] : rest
}

/**
 * Today's ballot in rank order with live approval counts, a box to approve each
 * Candidate, a Walk time filter for this member only, and a map of the Candidates the
 * filter shows.
 */
export function BallotSection({ lunch, member }: Props) {
  const client = useQueryClient()
  const filter = useForm({
    defaultValues: { maxWalk: "" },
    validators: { onChange: walkFilterSchema },
  })
  const maxWalk = useStore(filter.store, (state) => state.values.maxWalk)
  const filterError = useStore(filter.store, (state) =>
    firstError(state.fieldMeta.maxWalk?.errors ?? [])
  )
  const max = filterError === null && maxWalk !== "" ? Number(maxWalk) : null

  const ballot = useQuery({
    queryKey: keys.ballot(max),
    queryFn: () => command<Ballot>("today_ballot", { maxWalkMinutes: max }),
    placeholderData: keepPreviousData,
    refetchInterval: REFRESH_MS,
  })
  const vote = useLunchCommand({
    onMutate: async (lunchCommand) => {
      if (lunchCommand.type !== "cast_vote") return
      await client.cancelQueries({ queryKey: keys.ballots })
      client.setQueryData<Ballot>(
        keys.ballot(max),
        (current) =>
          current && {
            ...current,
            my_approved_place_ids: lunchCommand.approved_place_ids,
          }
      )
    },
    onSettled: () => client.invalidateQueries({ queryKey: keys.ballots }),
  })
  const pending = useLunchPending()
  const [showMap, setShowMap] = useState(false)

  const shownLunch = useRef(lunch)
  useEffect(() => {
    if (shownLunch.current === lunch) return
    shownLunch.current = lunch
    void client.invalidateQueries({ queryKey: keys.ballots })
  }, [client, lunch])

  const open = lunch.status === "open"
  const mine = ballot.data?.my_approved_place_ids ?? []
  const attending = lunch.attendees.some(
    (attendee) => attendee.member_id === member.id
  )
  const failure = vote.error ?? ballot.error

  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-end justify-between gap-2">
        <div className="flex items-center gap-2">
          <span className="text-base font-extrabold">Ballot</span>
          <Button
            type="button"
            variant="outline"
            size="sm"
            aria-expanded={showMap}
            onClick={() => setShowMap((shown) => !shown)}
          >
            {showMap ? "Hide map" : "Show map"}
          </Button>
        </div>
        <div className="flex items-center gap-1.5">
          <Label htmlFor="max-walk" className="text-sm text-muted-foreground">
            Max walk (min)
          </Label>
          <filter.Field name="maxWalk">
            {(field) => (
              <Input
                id="max-walk"
                type="number"
                min={0}
                className="w-20"
                placeholder="Any"
                value={field.state.value}
                step={1}
                aria-invalid={filterError !== null}
                onBlur={field.handleBlur}
                onChange={(event) => field.handleChange(event.target.value)}
              />
            )}
          </filter.Field>
        </div>
      </div>
      {showMap && (
        <PlaceMap
          pins={(ballot.data?.candidates ?? []).map((candidate) => ({
            place: candidate.place,
            flagged: candidate.flagged_for.length > 0,
          }))}
        />
      )}
      {open && (ballot.data?.candidates.length ?? 0) > 0 && (
        <p className="text-sm text-muted-foreground">
          Tick every Place you are happy with.
          {!attending && " Voting makes you an Attendee."}
        </p>
      )}
      {filterError && (
        <p className="text-sm text-muted-foreground">
          {filterError} Showing every Candidate.
        </p>
      )}
      {ballot.data?.candidates.length === 0 && (
        <div className="flex items-center gap-2">
          <Lana mood="sniffing" size={56} />
          <p className="text-sm text-muted-foreground">
            {max === null
              ? "No Candidates. Nominate a Place that serves every Attendee's Restrictions and fits the Format."
              : "No Candidates within that Walk time."}
          </p>
        </div>
      )}
      <ul className="flex flex-col divide-y">
        {ballot.data?.candidates.map((candidate) => {
          const flaggedForMe = candidate.flagged_for.some(
            (attendee) => attendee.member_id === member.id
          )
          const boxId = `approve-${candidate.place.id}`
          return (
            <li key={candidate.place.id} className="flex flex-col gap-1 py-2">
              <div className="flex items-center justify-between gap-2">
                <div className="flex min-w-0 items-center gap-2">
                  <Checkbox
                    id={boxId}
                    aria-label={`Approve ${candidate.place.name}`}
                    checked={mine.includes(candidate.place.id)}
                    disabled={!open || pending}
                    onCheckedChange={(checked) => {
                      const next = withApproval(
                        mine,
                        candidate.place.id,
                        checked === true
                      )
                      vote.mutate({
                        type: "cast_vote",
                        approved_place_ids: next,
                      })
                    }}
                  />
                  <Label htmlFor={boxId} className="truncate font-medium">
                    {candidate.place.name}
                  </Label>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  {candidate.source === "recent_winner" && (
                    <Badge variant="outline">Recent winner</Badge>
                  )}
                  <Badge variant="secondary">
                    {candidate.approvals}{" "}
                    {candidate.approvals === 1 ? "approval" : "approvals"}
                  </Badge>
                </div>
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
      {failure && (
        <p role="alert" className="text-sm text-destructive">
          {errorMessage(failure)}
        </p>
      )}
    </div>
  )
}
