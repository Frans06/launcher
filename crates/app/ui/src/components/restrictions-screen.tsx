import { useForm } from "@tanstack/react-form"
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
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { byName, type MemberRestrictions, type Restriction } from "@/lib/api"
import { command, errorMessage, keys } from "@/lib/query"
import { restrictionSchema } from "@/lib/schemas"

/** The shared Restriction list, every name in order. */
export function useRestrictions() {
  return useQuery({
    queryKey: keys.restrictions,
    queryFn: () => command<Restriction[]>("list_restrictions"),
  })
}

/** The shared Restriction list, with the member's own Restrictions checked. */
export function RestrictionsScreen() {
  const client = useQueryClient()
  const restrictions = useRestrictions()
  const mine = useQuery({
    queryKey: keys.myRestrictions,
    queryFn: () => command<MemberRestrictions>("my_restrictions"),
  })
  const choose = useMutation({
    mutationFn: (restrictionIds: string[]) =>
      command<MemberRestrictions>("set_my_restrictions", { restrictionIds }),
    onSuccess: (saved) => client.setQueryData(keys.myRestrictions, saved),
  })
  const add = useMutation({
    mutationFn: (name: string) =>
      command<Restriction>("add_restriction", { name }),
    onSuccess: (added) =>
      client.setQueryData<Restriction[]>(keys.restrictions, (current) =>
        [...(current ?? []), added].sort(byName)
      ),
  })
  const form = useForm({
    defaultValues: { name: "" },
    validators: { onSubmit: restrictionSchema },
    onSubmit: async ({ value, formApi }) => {
      choose.reset()
      await add.mutateAsync(value.name)
      formApi.reset()
    },
  })

  const mineIds = mine.data?.restriction_ids ?? []
  const pending = choose.isPending || add.isPending
  const failure = restrictions.error ?? mine.error ?? choose.error ?? add.error

  function toggle(id: string, checked: boolean) {
    add.reset()
    choose.mutate(
      checked ? [...mineIds, id] : mineIds.filter((other) => other !== id)
    )
  }

  return (
    <div className="flex w-full flex-col gap-3">
      <LanaSays mood="waiting">
        Lana&apos;s only Restriction is chocolate. What are yours?
      </LanaSays>
      <Card className="w-full">
        <CardHeader>
          <CardTitle>My Restrictions</CardTitle>
          <CardDescription>
            Check the Restrictions that apply to you. Only you can change them.
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          {restrictions.isPending && !failure && (
            <p className="text-sm text-muted-foreground">Loading…</p>
          )}
          {restrictions.data?.length === 0 && (
            <p className="text-sm text-muted-foreground">
              The shared list is empty. Add the first Restriction below.
            </p>
          )}
          <ul className="flex flex-col gap-2">
            {restrictions.data?.map((restriction) => (
              <li key={restriction.id} className="flex items-center gap-2">
                <Checkbox
                  id={`mine-${restriction.id}`}
                  checked={mineIds.includes(restriction.id)}
                  disabled={pending}
                  onCheckedChange={(checked) => toggle(restriction.id, checked)}
                />
                <Label htmlFor={`mine-${restriction.id}`}>
                  {restriction.name}
                </Label>
              </li>
            ))}
          </ul>
          <form
            onSubmit={(event) => {
              event.preventDefault()
              form.handleSubmit().catch(() => {})
            }}
            className="flex items-end gap-2"
          >
            <form.Field name="name">
              {(field) => (
                <div className="flex flex-1 flex-col gap-1.5">
                  <Label htmlFor="new-restriction">
                    Add to the shared list
                  </Label>
                  <Input
                    id="new-restriction"
                    placeholder="Halal"
                    required
                    value={field.state.value}
                    onBlur={field.handleBlur}
                    onChange={(event) => field.handleChange(event.target.value)}
                  />
                </div>
              )}
            </form.Field>
            <form.Subscribe
              selector={(state) => state.values.name.trim() === ""}
            >
              {(blank) => (
                <Button type="submit" disabled={pending || blank}>
                  Add
                </Button>
              )}
            </form.Subscribe>
          </form>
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
