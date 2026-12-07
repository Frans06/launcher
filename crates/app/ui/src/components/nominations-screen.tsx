import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

import { LanaSays } from "@/components/lana"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { usePlaces } from "@/components/places-screen"
import type { Member } from "@/hooks/use-session"
import { byName, type Nomination, type Place } from "@/lib/api"
import { command, errorMessage, keys } from "@/lib/query"

type Props = { member: Member }

function byPlaceThenNominator(a: Nomination, b: Nomination): number {
  return (
    byName({ name: a.place_name }, { name: b.place_name }) ||
    byName({ name: a.nominator_name }, { name: b.nominator_name })
  )
}

/** Open Nominations, and the Places the member can still nominate. */
export function NominationsScreen({ member }: Props) {
  const client = useQueryClient()
  const nominations = useQuery({
    queryKey: keys.nominations,
    queryFn: () => command<Nomination[]>("list_nominations"),
  })
  const placeList = usePlaces()
  const places = placeList.data ?? []
  // A refusal may come from a change made elsewhere: show the current lists.
  const reload = () => {
    client.invalidateQueries({ queryKey: keys.nominations })
    client.invalidateQueries({ queryKey: keys.places })
  }
  const nominate = useMutation({
    mutationFn: (place: Place) =>
      command<Nomination>("nominate", { placeId: place.id }),
    onSuccess: (added) =>
      client.setQueryData<Nomination[]>(keys.nominations, (current) =>
        [...(current ?? []), added].sort(byPlaceThenNominator)
      ),
    onError: reload,
  })
  const withdraw = useMutation({
    mutationFn: async (nomination: Nomination) => {
      await command<null>("withdraw_nomination", {
        nominationId: nomination.id,
      })
      return nomination
    },
    onSuccess: (withdrawn) =>
      client.setQueryData<Nomination[]>(keys.nominations, (current) =>
        (current ?? []).filter((other) => other.id !== withdrawn.id)
      ),
    onError: reload,
  })
  const pending = nominate.isPending || withdraw.isPending
  const failure =
    nominate.error ?? withdraw.error ?? nominations.error ?? placeList.error

  const mine = new Set(
    (nominations.data ?? [])
      .filter((nomination) => nomination.nominator_id === member.id)
      .map((nomination) => nomination.place_id)
  )
  const nominable = [...places]
    .filter((place) => !mine.has(place.id))
    .sort(byName)

  return (
    <div className="flex w-full flex-col gap-3">
      <LanaSays mood="sniffing">
        Point Lana at a Place and she won&apos;t forget it until it wins.
      </LanaSays>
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
          {nominations.isPending && !failure && (
            <p className="text-sm text-muted-foreground">Loading…</p>
          )}
          {nominations.data?.length === 0 && (
            <p className="text-sm text-muted-foreground">
              No open Nominations.
            </p>
          )}
          <ul className="flex flex-col divide-y">
            {nominations.data?.map((nomination) => (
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
                    onClick={() => {
                      nominate.reset()
                      withdraw.mutate(nomination)
                    }}
                  >
                    Withdraw
                  </Button>
                )}
              </li>
            ))}
          </ul>
          {failure && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(failure)}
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
                  onClick={() => {
                    withdraw.reset()
                    nominate.mutate(place)
                  }}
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
