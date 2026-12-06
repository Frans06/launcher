import { useEffect, useState, type FormEvent } from "react"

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
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  byName,
  command,
  errorMessage,
  MAX_WALK_MINUTES,
  SERVICES,
  type Place,
  type PlaceInput,
  type Restriction,
  type Service,
} from "@/lib/api"

type Props = { onSignedOut: () => void }

const EMPTY: PlaceInput = {
  name: "",
  walk_minutes: 5,
  services: [],
  served_restriction_ids: [],
}

function toggled<T>(values: T[], value: T, on: boolean): T[] {
  return on ? [...values, value] : values.filter((other) => other !== value)
}

type EditorProps = {
  /** The Place being edited, or `null` for a new one. */
  place: Place | null
  restrictions: Restriction[]
  onSave: (input: PlaceInput) => Promise<string | null>
  onCancel: () => void
}

function PlaceEditor({ place, restrictions, onSave, onCancel }: EditorProps) {
  const [input, setInput] = useState<PlaceInput>(place ?? EMPTY)
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)
  const noService = input.services.length === 0

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setPending(true)
    setError(await onSave(input))
    setPending(false)
  }

  return (
    <Card className="w-full">
      <form onSubmit={submit} className="flex flex-col gap-4">
        <CardHeader>
          <CardTitle>{place ? `Edit ${place.name}` : "Add a Place"}</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="place-name">Name</Label>
            <Input
              id="place-name"
              required
              autoFocus
              value={input.name}
              onChange={(event) =>
                setInput({ ...input, name: event.target.value })
              }
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <Label htmlFor="place-walk">Walk time (minutes, one way)</Label>
            <Input
              id="place-walk"
              type="number"
              min={0}
              max={MAX_WALK_MINUTES}
              required
              value={input.walk_minutes}
              onChange={(event) =>
                setInput({ ...input, walk_minutes: Number(event.target.value) })
              }
            />
          </div>
          <fieldset className="flex flex-col gap-2">
            <legend className="mb-1 text-sm font-medium">Services</legend>
            {SERVICES.map(({ value, label }) => (
              <div key={value} className="flex items-center gap-2">
                <Checkbox
                  id={`service-${value}`}
                  checked={input.services.includes(value)}
                  onCheckedChange={(checked) =>
                    setInput({
                      ...input,
                      services: toggled<Service>(
                        input.services,
                        value,
                        checked
                      ),
                    })
                  }
                />
                <Label htmlFor={`service-${value}`}>{label}</Label>
              </div>
            ))}
            {noService && (
              <p className="text-sm text-muted-foreground">
                Choose at least one Service.
              </p>
            )}
          </fieldset>
          <fieldset className="flex flex-col gap-2">
            <legend className="mb-1 text-sm font-medium">Serves</legend>
            {restrictions.length === 0 && (
              <p className="text-sm text-muted-foreground">
                No Restrictions on the shared list yet.
              </p>
            )}
            {restrictions.map((restriction) => (
              <div key={restriction.id} className="flex items-center gap-2">
                <Checkbox
                  id={`serves-${restriction.id}`}
                  checked={input.served_restriction_ids.includes(
                    restriction.id
                  )}
                  onCheckedChange={(checked) =>
                    setInput({
                      ...input,
                      served_restriction_ids: toggled(
                        input.served_restriction_ids,
                        restriction.id,
                        checked
                      ),
                    })
                  }
                />
                <Label htmlFor={`serves-${restriction.id}`}>
                  {restriction.name}
                </Label>
              </div>
            ))}
          </fieldset>
          {error && (
            <p role="alert" className="text-sm text-destructive">
              {error}
            </p>
          )}
        </CardContent>
        <CardFooter className="gap-2">
          <Button type="submit" disabled={pending || noService}>
            {place ? "Save" : "Add Place"}
          </Button>
          <Button type="button" variant="outline" onClick={onCancel}>
            Cancel
          </Button>
        </CardFooter>
      </form>
    </Card>
  )
}

function serviceLabel(service: Service): string {
  return SERVICES.find(({ value }) => value === service)?.label ?? service
}

/** The team's Places, with a form to add or edit one. */
export function PlacesScreen({ onSignedOut }: Props) {
  const [places, setPlaces] = useState<Place[] | null>(null)
  const [restrictions, setRestrictions] = useState<Restriction[]>([])
  const [editing, setEditing] = useState<Place | "new" | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let active = true
    Promise.all([
      command<Place[]>("list_places", {}, onSignedOut),
      command<Restriction[]>("list_restrictions", {}, onSignedOut),
    ])
      .then(([listed, shared]) => {
        if (!active) return
        setPlaces(listed)
        setRestrictions(shared)
      })
      .catch((failure) => {
        if (active) setError(errorMessage(failure))
      })
    return () => {
      active = false
    }
  }, [onSignedOut])

  async function save(input: PlaceInput): Promise<string | null> {
    try {
      const saved =
        editing === "new" || editing === null
          ? await command<Place>("add_place", { input }, onSignedOut)
          : await command<Place>(
              "edit_place",
              { placeId: editing.id, input },
              onSignedOut
            )
      setPlaces((current) =>
        [
          ...(current ?? []).filter((place) => place.id !== saved.id),
          saved,
        ].sort(byName)
      )
      setEditing(null)
      return null
    } catch (failure) {
      return errorMessage(failure)
    }
  }

  if (editing !== null) {
    return (
      <PlaceEditor
        place={editing === "new" ? null : editing}
        restrictions={restrictions}
        onSave={save}
        onCancel={() => setEditing(null)}
      />
    )
  }

  const restrictionName = (id: string) =>
    restrictions.find((restriction) => restriction.id === id)?.name ?? id

  return (
    <Card className="w-full">
      <CardHeader>
        <CardTitle>Places</CardTitle>
        <CardDescription>Where the team can get lunch.</CardDescription>
        <CardAction>
          <Button size="sm" onClick={() => setEditing("new")}>
            Add Place
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {places === null && !error && (
          <p className="text-sm text-muted-foreground">Loading…</p>
        )}
        {places?.length === 0 && (
          <p className="text-sm text-muted-foreground">No Places yet.</p>
        )}
        <ul className="flex flex-col divide-y">
          {places?.map((place) => (
            <li
              key={place.id}
              className="flex items-start justify-between gap-2 py-2"
            >
              <div className="flex min-w-0 flex-col gap-1">
                <span className="truncate font-medium">{place.name}</span>
                <span className="text-sm text-muted-foreground">
                  {place.walk_minutes} min walk ·{" "}
                  {place.services.map(serviceLabel).join(", ")}
                </span>
                {place.served_restriction_ids.length > 0 && (
                  <div className="flex flex-wrap gap-1">
                    {place.served_restriction_ids.map((id) => (
                      <Badge key={id} variant="secondary">
                        {restrictionName(id)}
                      </Badge>
                    ))}
                  </div>
                )}
              </div>
              <Button
                variant="outline"
                size="sm"
                onClick={() => setEditing(place)}
              >
                Edit
              </Button>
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
  )
}
