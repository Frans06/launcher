import { useEffect, useRef, useState } from "react"

import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import type { Location } from "@/lib/api"
import type {
  FoundPlace,
  PlaceSearch,
  PlaceSuggestion,
} from "@/lib/place-search"

/** Fewer characters than this ask for no suggestions. */
const MIN_CHARACTERS = 3
/** Suggestions are asked for once typing pauses this long. */
const PAUSE_MS = 300
const MAX_SUGGESTIONS = 5

type Props = {
  search: PlaceSearch
  /** Suggestions near this point come first. */
  near: Location | null
  /** Called with the Place of a picked suggestion. */
  onFound: (found: FoundPlace) => void
}

/**
 * A box that searches Google Places by name or address as the member types, and lists at
 * most five suggestions. The list shows the answer to the latest text asked; it stays while
 * the member types on, until the next answer. A failed search, a pick, clearing the box, or
 * Escape empties the list; clearing and Escape change nothing else.
 */
export function PlaceSearchBox({ search, near, onFound }: Props) {
  const [text, setText] = useState("")
  const [answer, setAnswer] = useState<PlaceSuggestion[]>([])
  const [failed, setFailed] = useState(false)
  const latest = useRef(0)
  const query = text.trim()
  const suggestions = query.length >= MIN_CHARACTERS ? answer : []

  useEffect(() => {
    const request = ++latest.current
    if (query.length < MIN_CHARACTERS) return
    const timer = setTimeout(() => {
      search.suggest(query, near).then(
        (found) => {
          if (latest.current === request) {
            setAnswer(found.slice(0, MAX_SUGGESTIONS))
          }
        },
        () => {
          if (latest.current === request) {
            setAnswer([])
            setFailed(true)
          }
        }
      )
    }, PAUSE_MS)
    return () => clearTimeout(timer)
  }, [query, search, near])

  const clear = () => {
    setText("")
    setAnswer([])
    setFailed(false)
    search.end()
  }

  const pick = (suggestion: PlaceSuggestion) => {
    setText("")
    setAnswer([])
    search.pick(suggestion).then(onFound, () => setFailed(true))
  }

  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex gap-2">
        <Input
          aria-label="Search Google Maps"
          placeholder="Search by name or address"
          value={text}
          onChange={(event) => {
            setText(event.target.value)
            setFailed(false)
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") clear()
          }}
        />
        {text !== "" && (
          <Button type="button" variant="outline" size="sm" onClick={clear}>
            Clear search
          </Button>
        )}
      </div>
      {failed && (
        <p className="text-sm text-muted-foreground">Search not available.</p>
      )}
      {suggestions.length > 0 && (
        <div className="flex flex-col rounded-md border">
          <ul aria-label="Search results" className="flex flex-col divide-y">
            {suggestions.map((suggestion) => (
              <li key={suggestion.id}>
                <button
                  type="button"
                  className="flex w-full flex-col items-start px-3 py-1.5 text-left hover:bg-muted"
                  onClick={() => pick(suggestion)}
                >
                  <span className="text-sm font-medium">{suggestion.main}</span>
                  <span className="text-xs text-muted-foreground">
                    {suggestion.secondary}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          <p className="px-3 py-1 text-right text-xs text-muted-foreground">
            Powered by Google
          </p>
        </div>
      )}
    </div>
  )
}
