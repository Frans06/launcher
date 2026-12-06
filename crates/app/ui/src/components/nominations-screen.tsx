import { useCallback, useEffect, useState } from "react"

import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import type { Member } from "@/hooks/use-session"
import {
  byName,
  command,
  errorMessage,
  type Nomination,
  type Place,
} from "@/lib/api"

type Props = { member: Member; onSignedOut: () => void }

function byPlaceThenNominator(a: Nomination, b: Nomination): number {
  return (
    byName({ name: a.place_name }, { name: b.place_name }) ||
    byName({ name: a.nominator_name }, { name: b.nominator_name })
  )
}

/** Open Nominations, and the Places the member can still nominate. */
export function NominationsScreen({ member, onSignedOut }: Props) {
  const [nominations, setNominations] = useState<Nomination[] | null>(null)
  const [places, setPlaces] = useState<Place[]>([])
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  const load = useCallback(
    () =>
      Promise.all([
        command<Nomination[]>("list_nominations", {}, onSignedOut),
        command<Place[]>("list_places", {}, onSignedOut),
      ]),
    [onSignedOut]
  )

  useEffect(() => {
    let active = true
    load()
      .then(([open, listed]) => {
        if (!active) return
        setNominations(open)
        setPlaces(listed)
      })
      .catch((failure) => {
        if (active) setError(errorMessage(failure))
      })
    return () => {
      active = false
    }
  }, [load])

  async function run(action: () => Promise<void>) {
    setPending(true)
    setError(null)
    try {
      await action()
    } catch (failure) {
      setError(errorMessage(failure))
      // The refusal may come from a change made elsewhere: show the current lists.
      load()
        .then(([open, listed]) => {
          setNominations(open)
          setPlaces(listed)
        })
        .catch(() => {})
    } finally {
      setPending(false)
    }
  }

  const nominate = (place: Place) =>
    run(async () => {
      const added = await command<Nomination>(
        "nominate",
        { placeId: place.id },
        onSignedOut
      )
      setNominations((current) =>
        [...(current ?? []), added].sort(byPlaceThenNominator)
      )
    })

  const withdraw = (nomination: Nomination) =>
    run(async () => {
      await command<null>(
        "withdraw_nomination",
        { nominationId: nomination.id },
        onSignedOut
      )
      setNominations((current) =>
        (current ?? []).filter((other) => other.id !== nomination.id)
      )
    })

  const mine = new Set(
    (nominations ?? [])
      .filter((nomination) => nomination.nominator_id === member.id)
      .map((nomination) => nomination.place_id)
  )
  const nominable = [...places]
    .filter((place) => !mine.has(place.id))
    .sort(byName)

  return (
    <div className="flex w-full flex-col gap-3">
      <Card className="w-full">
        <CardHeader>
          <CardTitle>Nominations</CardTitle>
          <CardDescription>
            Open Nominations are on the ballot of each Lunch where they are
            eligible. They stay open until the Place wins or the nominator
            withdraws.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          {nominations === null && !error && (
            <p className="text-sm text-muted-foreground">Loading…</p>
          )}
          {nominations?.length === 0 && (
            <p className="text-sm text-muted-foreground">
              No open Nominations.
            </p>
          )}
          <ul className="flex flex-col divide-y">
            {nominations?.map((nomination) => (
              <li
                key={nomination.id}
                className="flex items-center justify-between gap-2 py-2"
              >
                <div className="flex min-w-0 flex-col">
                  <span className="truncate font-medium">
                    {nomination.place_name}
                  </span>
                  <span className="text-sm text-muted-foreground">
                    Nominated by{" "}
                    {nomination.nominator_id === member.id
                      ? "you"
                      : nomination.nominator_name}
                  </span>
                </div>
                {nomination.nominator_id === member.id && (
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={pending}
                    onClick={() => withdraw(nomination)}
                  >
                    Withdraw
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
        </CardContent>
      </Card>
      <Card className="w-full">
        <CardHeader>
          <CardTitle>Nominate a Place</CardTitle>
        </CardHeader>
        <CardContent>
          {nominable.length === 0 && (
            <p className="text-sm text-muted-foreground">
              {places.length === 0
                ? "Add a Place first."
                : "You have nominated every Place."}
            </p>
          )}
          <ul className="flex flex-col divide-y">
            {nominable.map((place) => (
              <li
                key={place.id}
                className="flex items-center justify-between gap-2 py-2"
              >
                <span className="truncate">{place.name}</span>
                <Button
                  size="sm"
                  disabled={pending}
                  onClick={() => nominate(place)}
                >
                  Nominate
                </Button>
              </li>
            ))}
          </ul>
        </CardContent>
      </Card>
    </div>
  )
}
