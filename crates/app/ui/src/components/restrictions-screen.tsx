import { useEffect, useState, type FormEvent } from "react"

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
import {
  byName,
  command,
  errorMessage,
  type MemberRestrictions,
  type Restriction,
} from "@/lib/api"

type Props = { onSignedOut: () => void }

/** The shared Restriction list, with the member's own Restrictions checked. */
export function RestrictionsScreen({ onSignedOut }: Props) {
  const [restrictions, setRestrictions] = useState<Restriction[] | null>(null)
  const [mine, setMine] = useState<string[]>([])
  const [name, setName] = useState("")
  const [error, setError] = useState<string | null>(null)
  const [pending, setPending] = useState(false)

  useEffect(() => {
    let active = true
    Promise.all([
      command<Restriction[]>("list_restrictions", {}, onSignedOut),
      command<MemberRestrictions>("my_restrictions", {}, onSignedOut),
    ])
      .then(([shared, own]) => {
        if (!active) return
        setRestrictions(shared)
        setMine(own.restriction_ids)
      })
      .catch((failure) => {
        if (active) setError(errorMessage(failure))
      })
    return () => {
      active = false
    }
  }, [onSignedOut])

  async function toggle(id: string, checked: boolean) {
    const next = checked ? [...mine, id] : mine.filter((other) => other !== id)
    setPending(true)
    setError(null)
    try {
      const saved = await command<MemberRestrictions>(
        "set_my_restrictions",
        { restrictionIds: next },
        onSignedOut
      )
      setMine(saved.restriction_ids)
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setPending(false)
    }
  }

  async function add(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    setPending(true)
    setError(null)
    try {
      const added = await command<Restriction>(
        "add_restriction",
        { name },
        onSignedOut
      )
      setRestrictions((current) => [...(current ?? []), added].sort(byName))
      setName("")
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setPending(false)
    }
  }

  return (
    <Card className="w-full">
      <CardHeader>
        <CardTitle>My Restrictions</CardTitle>
        <CardDescription>
          Check the Restrictions that apply to you. Only you can change them.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {restrictions === null && !error && (
          <p className="text-sm text-muted-foreground">Loading…</p>
        )}
        {restrictions?.length === 0 && (
          <p className="text-sm text-muted-foreground">
            The shared list is empty. Add the first Restriction below.
          </p>
        )}
        <ul className="flex flex-col gap-2">
          {restrictions?.map((restriction) => (
            <li key={restriction.id} className="flex items-center gap-2">
              <Checkbox
                id={`mine-${restriction.id}`}
                checked={mine.includes(restriction.id)}
                disabled={pending}
                onCheckedChange={(checked) => toggle(restriction.id, checked)}
              />
              <Label htmlFor={`mine-${restriction.id}`}>
                {restriction.name}
              </Label>
            </li>
          ))}
        </ul>
        <form onSubmit={add} className="flex items-end gap-2">
          <div className="flex flex-1 flex-col gap-1.5">
            <Label htmlFor="new-restriction">Add to the shared list</Label>
            <Input
              id="new-restriction"
              placeholder="Halal"
              required
              value={name}
              onChange={(event) => setName(event.target.value)}
            />
          </div>
          <Button type="submit" disabled={pending || name.trim() === ""}>
            Add
          </Button>
        </form>
        {error && (
          <p role="alert" className="text-sm text-destructive">
            {error}
          </p>
        )}
      </CardContent>
    </Card>
  )
}
