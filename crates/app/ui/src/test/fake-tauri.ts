import type { Member, SessionState } from "@/hooks/use-session"
import type {
  Ballot,
  Candidate,
  CommandError,
  Lunch,
  LunchCommand,
  MapConfig,
  MemberRestrictions,
  Nomination,
  Place,
  PlaceInput,
  Restriction,
  TodayLunch,
} from "@/lib/api"

export const TODAY = "2026-12-05"

export const ada: Member = {
  id: "member-1",
  name: "Ada",
  email: "ada@example.test",
}
export const bob: Member = {
  id: "member-2",
  name: "Bob",
  email: "bob@example.test",
}
export const ADA_PASSWORD = "ada's password"

type Args = Record<string, unknown>
type EventHandler = (event: { payload: unknown }) => void

/** A place on the ballot, as the fake builds it. */
type BallotEntry = {
  place: Place
  source: Candidate["source"]
  flagged_for?: Candidate["flagged_for"]
}

export const OFFICE = { lat: 43.6448, lng: -79.3965 }

/** A map config with a key, a map ID and the office at `OFFICE`. */
export const CONFIGURED_MAP: MapConfig = {
  google: { api_key: "test-maps-key", map_id: "luncher-map-id" },
  office: OFFICE,
}

/**
 * In-memory stand-in for the Rust side of the app: answers each Tauri command the way the
 * real command does, records every call, and delivers events to `listen` handlers.
 */
export class FakeBackend {
  member: Member | null = ada
  restrictions: Restriction[] = []
  mine: string[] = []
  places: Place[] = []
  nominations: Nomination[] = []
  lunch: Lunch | null = null
  ballot: BallotEntry[] = []
  votes = new Map<string, string[]>()
  mapConfig: MapConfig = { google: null, office: null }
  calls: { name: string; args: Args }[] = []
  private failures = new Map<string, unknown>()
  private holds = new Map<string, Promise<void>>()
  private handlers = new Map<string, Set<EventHandler>>()
  private nextId = 1

  /** The next call of `name` rejects with `error` instead of answering. */
  failNext(name: string, error: unknown) {
    this.failures.set(name, error)
  }

  /**
   * The next call of `name` waits to answer until the returned function runs. It answers
   * from the state at that moment.
   */
  holdNext(name: string): () => void {
    let release = () => {}
    this.holds.set(name, new Promise((resolve) => (release = resolve)))
    return () => release()
  }

  /** Delivers `payload` to every `listen` handler of `event`. */
  emit(event: string, payload: unknown = null) {
    for (const handler of this.handlers.get(event) ?? []) handler({ payload })
  }

  /** The calls of command `name`, oldest first. */
  callsOf(name: string): Args[] {
    return this.calls
      .filter((call) => call.name === name)
      .map((call) => call.args)
  }

  async listen(event: string, handler: EventHandler): Promise<() => void> {
    const set = this.handlers.get(event) ?? new Set()
    set.add(handler)
    this.handlers.set(event, set)
    return () => set.delete(handler)
  }

  async invoke(name: string, args: Args = {}): Promise<unknown> {
    this.calls.push({ name, args })
    const hold = this.holds.get(name)
    if (hold) {
      this.holds.delete(name)
      await hold
    }
    if (this.failures.has(name)) {
      const error = this.failures.get(name)
      this.failures.delete(name)
      throw error
    }
    return this.answer(name, args)
  }

  private id(prefix: string): string {
    return `${prefix}-${this.nextId++}`
  }

  private signedIn(): Member {
    if (this.member === null) {
      throw {
        signed_out: true,
        message: "Your session ended. Sign in again.",
      } satisfies CommandError
    }
    return this.member
  }

  private today(): TodayLunch {
    return { date: TODAY, lunch: this.lunch }
  }

  private answer(name: string, args: Args): unknown {
    switch (name) {
      case "session_state":
        return this.session()
      case "sign_in":
        if (args.email !== ada.email || args.password !== ADA_PASSWORD) {
          throw "The email or password is wrong."
        }
        this.member = ada
        return this.session()
      case "sign_out":
        this.member = null
        return this.session()
      case "server_status":
        return {
          server_url: "http://127.0.0.1:8787",
          reachable: true,
          server_time_ms: 0,
          error: null,
        }
    }
    const member = this.signedIn()
    switch (name) {
      case "list_restrictions":
        return [...this.restrictions]
      case "add_restriction": {
        const added = { id: this.id("restriction"), name: String(args.name) }
        this.restrictions.push(added)
        return added
      }
      case "my_restrictions":
        return { restriction_ids: [...this.mine] } satisfies MemberRestrictions
      case "set_my_restrictions":
        this.mine = [...(args.restrictionIds as string[])]
        return { restriction_ids: [...this.mine] } satisfies MemberRestrictions
      case "list_places":
        return [...this.places]
      case "add_place": {
        const added = { id: this.id("place"), ...(args.input as PlaceInput) }
        this.places.push(added)
        return added
      }
      case "edit_place": {
        const edited = {
          id: String(args.placeId),
          ...(args.input as PlaceInput),
        }
        this.places = this.places.map((place) =>
          place.id === edited.id ? edited : place
        )
        return edited
      }
      case "map_config":
        return this.mapConfig
      case "list_nominations":
        return [...this.nominations]
      case "nominate": {
        const place = this.places.find((other) => other.id === args.placeId)!
        const added: Nomination = {
          id: this.id("nomination"),
          place_id: place.id,
          place_name: place.name,
          nominator_id: member.id,
          nominator_name: member.name,
        }
        this.nominations.push(added)
        return added
      }
      case "withdraw_nomination":
        this.nominations = this.nominations.filter(
          (other) => other.id !== args.nominationId
        )
        return null
      case "today_lunch":
        return this.today()
      case "today_ballot":
        return this.ballotFor(member, args.maxWalkMinutes as number | null)
      case "lunch_command":
        this.apply(member, args.command as LunchCommand)
        return this.today()
    }
    throw new Error(`the fake has no command ${name}`)
  }

  private session(): SessionState {
    return this.member
      ? { status: "signed_in", member: this.member }
      : { status: "signed_out" }
  }

  private ballotFor(member: Member, maxWalkMinutes: number | null): Ballot {
    const candidates = this.ballot
      .filter(
        ({ place }) =>
          maxWalkMinutes === null || place.walk_minutes <= maxWalkMinutes
      )
      .map(({ place, source, flagged_for }) => ({
        place,
        source,
        flagged_for: flagged_for ?? [],
        approvals: [...this.votes.values()].filter((ids) =>
          ids.includes(place.id)
        ).length,
      }))
    return {
      candidates,
      my_approved_place_ids: this.votes.get(member.id) ?? [],
    }
  }

  private apply(member: Member, command: LunchCommand) {
    if (command.type === "start_lunch") {
      this.lunch = lunchOf({
        format: command.format,
        departure_time_ms: command.departure_time_ms,
        started_by_id: member.id,
        started_by_name: member.name,
      })
      return
    }
    const lunch = this.lunch!
    const join = () => {
      if (
        !lunch.attendees.some((attendee) => attendee.member_id === member.id)
      ) {
        lunch.attendees = [
          ...lunch.attendees,
          { member_id: member.id, name: member.name, time_limit_ms: null },
        ]
      }
    }
    switch (command.type) {
      case "join":
        join()
        break
      case "set_format":
        lunch.format = command.format
        break
      case "set_time_limit":
        lunch.attendees = lunch.attendees.map((attendee) =>
          attendee.member_id === member.id
            ? { ...attendee, time_limit_ms: command.time_limit_ms }
            : attendee
        )
        break
      case "cast_vote":
        join()
        lunch.format_locked = true
        this.votes.set(member.id, command.approved_place_ids)
        break
    }
    this.lunch = { ...lunch }
  }
}

/** A Lunch for today, open, leaving at 12:30 local time, with `overrides`. */
export function lunchOf(overrides: Partial<Lunch> = {}): Lunch {
  const departure = new Date()
  departure.setHours(12, 30, 0, 0)
  return {
    date: TODAY,
    format: "eat_out",
    departure_time_ms: departure.getTime(),
    voting_closes_at_ms: departure.getTime() - 10 * 60_000,
    started_by_id: bob.id,
    started_by_name: bob.name,
    format_locked: false,
    status: "open",
    winner: null,
    attendees: [],
    ...overrides,
  }
}

export function placeOf(
  id: string,
  name: string,
  overrides: Partial<Place> = {}
): Place {
  return {
    id,
    name,
    walk_minutes: 5,
    services: ["dine_in"],
    served_restriction_ids: [],
    ...overrides,
  }
}

/** The backend the Tauri mocks talk to; `setup.ts` makes a new one before each test. */
export const fake: { backend: FakeBackend } = { backend: new FakeBackend() }
