import { z } from "zod"

import { MAX_WALK_MINUTES } from "@/lib/api"

/** A time input's value, `HH:MM`. */
const clockTime = z
  .string()
  .regex(/^([01]\d|2[0-3]):[0-5]\d$/, "Choose a time.")

export const signInSchema = z.object({
  email: z.string().trim().min(1, "Type your email."),
  password: z.string().min(1, "Type your password."),
})

export const restrictionSchema = z.object({
  name: z.string().trim().min(1, "Type a name."),
})

export const placeSchema = z.object({
  name: z.string().trim().min(1, "Type a name."),
  walk_minutes: z
    .number("Type the Walk time in minutes.")
    .int("Type a whole number of minutes.")
    .min(0, "The Walk time cannot be negative.")
    .max(
      MAX_WALK_MINUTES,
      `The Walk time is at most ${MAX_WALK_MINUTES} minutes.`
    ),
  services: z
    .array(z.enum(["dine_in", "takeaway", "delivery"]))
    .min(1, "Choose at least one Service."),
  served_restriction_ids: z.array(z.string()),
  location: z.object({ lat: z.number(), lng: z.number() }).nullable(),
})

export const startLunchSchema = z.object({
  format: z.enum(["eat_out", "order_in"]),
  time: clockTime,
})

/** An empty time clears the Time limit. */
export const timeLimitSchema = z.object({
  time: z.union([z.literal(""), clockTime]),
})

/** An empty filter shows every Candidate. */
export const walkFilterSchema = z.object({
  maxWalk: z.string().regex(/^\d*$/, "Type a whole number of minutes."),
})

/** The first message of a field's validation errors, or `null`. */
export function firstError(errors: unknown[]): string | null {
  for (const error of errors) {
    if (typeof error === "string") return error
    if (error && typeof error === "object" && "message" in error) {
      return String(error.message)
    }
  }
  return null
}
