import { useState } from "react"
import { useForm } from "@tanstack/react-form"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"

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
import { FieldError } from "@/components/field-error"
import { LanaSays } from "@/components/lana"
import { PlaceMap } from "@/components/place-map"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { useRestrictions } from "@/components/restrictions-screen"
import {
  byName,
  MAX_WALK_MINUTES,
  SERVICES,
  type Place,
  type PlaceInput,
  type Restriction,
  type Service,
} from "@/lib/api"
import { command, errorMessage, keys } from "@/lib/query"
import { placeSchema } from "@/lib/schemas"

const EMPTY: PlaceInput = {
  name: "",
  walk_minutes: 5,
  services: [],
  served_restriction_ids: [],
  location: null,
}

function toggled<T>(values: T[], value: T, on: boolean): T[] {
  return on ? [...values, value] : values.filter((other) => other !== value)
}

type EditorProps = {
  /** The Place being edited, or `null` for a new one. */
  place: Place | null
  restrictions: Restriction[]
  onDone: () => void
}

function PlaceEditor({ place, restrictions, onDone }: EditorProps) {
  const client = useQueryClient()
  const save = useMutation({
    mutationFn: (input: PlaceInput) =>
      place === null
        ? command<Place>("add_place", { input })
        : command<Place>("edit_place", { placeId: place.id, input }),
    onSuccess: (saved) => {
      client.setQueryData<Place[]>(keys.places, (current) =>
        [
          ...(current ?? []).filter((other) => other.id !== saved.id),
          saved,
        ].sort(byName)
      )
      onDone()
    },
  })
  const form = useForm({
    defaultValues: place
      ? {
          name: place.name,
          walk_minutes: place.walk_minutes,
          services: place.services,
          served_restriction_ids: place.served_restriction_ids,
          location: place.location ?? null,
        }
      : EMPTY,
    validators: { onSubmit: placeSchema },
    onSubmit: async ({ value }) => {
      await save.mutateAsync(value)
    },
  })

  return (
    <Card className="w-full">
      <form
        onSubmit={(event) => {
          event.preventDefault()
          form.handleSubmit().catch(() => {})
        }}
        className="flex flex-col gap-4"
      >
        <CardHeader>
          <CardTitle>{place ? `Edit ${place.name}` : "Add a Place"}</CardTitle>
        </CardHeader>
        <CardContent className="flex flex-col gap-3">
          <form.Field name="name">
            {(field) => (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="place-name">Name</Label>
                <Input
                  id="place-name"
                  required
                  autoFocus
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) => field.handleChange(event.target.value)}
                />
                <FieldError errors={field.state.meta.errors} />
              </div>
            )}
          </form.Field>
          <form.Field name="walk_minutes">
            {(field) => (
              <div className="flex flex-col gap-1.5">
                <Label htmlFor="place-walk">Walk time (minutes, one way)</Label>
                <Input
                  id="place-walk"
                  type="number"
                  min={0}
                  max={MAX_WALK_MINUTES}
                  required
                  value={field.state.value}
                  onBlur={field.handleBlur}
                  onChange={(event) =>
                    field.handleChange(Number(event.target.value))
                  }
                />
                <FieldError errors={field.state.meta.errors} />
              </div>
            )}
          </form.Field>
          <form.Field name="services">
            {(field) => (
              <fieldset className="flex flex-col gap-2">
                <legend className="mb-1 text-sm font-medium">Services</legend>
                {SERVICES.map(({ value, label }) => (
                  <div key={value} className="flex items-center gap-2">
                    <Checkbox
                      id={`service-${value}`}
                      checked={field.state.value.includes(value)}
                      onCheckedChange={(checked) =>
                        field.handleChange(
                          toggled<Service>(field.state.value, value, checked)
                        )
                      }
                    />
                    <Label htmlFor={`service-${value}`}>{label}</Label>
                  </div>
                ))}
                {field.state.value.length === 0 && (
                  <p className="text-sm text-muted-foreground">
                    Choose at least one Service.
                  </p>
                )}
              </fieldset>
            )}
          </form.Field>
          <form.Field name="served_restriction_ids">
            {(field) => (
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
                      checked={field.state.value.includes(restriction.id)}
                      onCheckedChange={(checked) =>
                        field.handleChange(
                          toggled(field.state.value, restriction.id, checked)
                        )
                      }
                    />
                    <Label htmlFor={`serves-${restriction.id}`}>
                      {restriction.name}
                    </Label>
                  </div>
                ))}
              </fieldset>
            )}
          </form.Field>
          <form.Field name="location">
            {(field) => (
              <fieldset className="flex flex-col gap-2">
                <legend className="mb-1 text-sm font-medium">Location</legend>
                <PlaceMap
                  pins={[]}
                  picked={field.state.value}
                  onPick={(location) => field.handleChange(location)}
                  onFound={(found) => {
                    field.handleChange(found.location)
                    if (found.business && form.getFieldValue("name") === "") {
                      form.setFieldValue("name", found.name)
                    }
                  }}
                />
                {field.state.value ? (
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-sm text-muted-foreground">
                      {field.state.value.lat.toFixed(5)},{" "}
                      {field.state.value.lng.toFixed(5)}
                    </span>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      onClick={() => field.handleChange(null)}
                    >
                      Clear location
                    </Button>
                  </div>
                ) : (
                  <p className="text-sm text-muted-foreground">
                    No location yet. Click the map to set it.
                  </p>
                )}
              </fieldset>
            )}
          </form.Field>
          {save.error && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(save.error)}
            </p>
          )}
        </CardContent>
        <CardFooter className="gap-2">
          <form.Subscribe
            selector={(state) =>
              state.isSubmitting || state.values.services.length === 0
            }
          >
            {(blocked) => (
              <Button type="submit" disabled={blocked}>
                {place ? "Save" : "Add Place"}
              </Button>
            )}
          </form.Subscribe>
          <Button type="button" variant="outline" onClick={onDone}>
            Cancel
          </Button>
        </CardFooter>
      </form>
    </Card>
  )
}

/** The first validation message of a field, under it. */
function serviceLabel(service: Service): string {
  return SERVICES.find(({ value }) => value === service)?.label ?? service
}

/** Every Place, in name order. */
export function usePlaces() {
  return useQuery({
    queryKey: keys.places,
    queryFn: () => command<Place[]>("list_places"),
  })
}

/** The team's Places, with a form to add or edit one. */
export function PlacesScreen() {
  const places = usePlaces()
  const restrictionList = useRestrictions()
  const restrictions = restrictionList.data ?? []
  const [editing, setEditing] = useState<Place | "new" | null>(null)
  const failure = places.error ?? restrictionList.error

  if (editing !== null) {
    return (
      <div className="flex w-full flex-col gap-3">
        <LanaSays mood="sniffing">
          New smells! Tell Lana everything, she can&apos;t read menus.
        </LanaSays>
        <PlaceEditor
          place={editing === "new" ? null : editing}
          restrictions={restrictions}
          onDone={() => setEditing(null)}
        />
      </div>
    )
  }

  const restrictionName = (id: string) =>
    restrictions.find((restriction) => restriction.id === id)?.name ?? id

  return (
    <div className="flex w-full flex-col gap-3">
      <LanaSays mood="sniffing">
        Lana has sniffed every one of these. Twice.
      </LanaSays>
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
          <PlaceMap
            pins={(places.data ?? []).map((place) => ({
              place,
              flagged: false,
            }))}
          />
          {places.isPending && !failure && (
            <p className="text-sm text-muted-foreground">Loading…</p>
          )}
          {places.data?.length === 0 && (
            <p className="text-sm text-muted-foreground">No Places yet.</p>
          )}
          <ul className="flex flex-col divide-y">
            {places.data?.map((place) => (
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
          {failure && (
            <p role="alert" className="text-sm text-destructive">
              {errorMessage(failure)}
            </p>
          )}
        </CardContent>
      </Card>
    </div>
  )
}
