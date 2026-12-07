import { firstError } from "@/lib/schemas"

/** The first validation message of a form field, or nothing. */
export function FieldError({ errors }: { errors: unknown[] }) {
  const message = firstError(errors)
  return message ? <p className="text-sm text-destructive">{message}</p> : null
}
