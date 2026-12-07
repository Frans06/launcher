import type { ReactNode } from "react"
import { cn } from "cn"

/** How Lana feels; each screen picks one from the state it shows. */
export type LanaMood =
  "waiting" | "asleep" | "hungry" | "sniffing" | "happy" | "sad"

type Ears = { l: string; lin: string; r: string; rin: string; fold: boolean }

const EARS_UP: Ears = {
  l: "M40 36L24 8Q38 12 52 26Z",
  lin: "M40 32L28 13Q37 16 48 27Z",
  r: "M80 36L96 6Q84 12 68 26Z",
  rin: "M80 32L93 11Q84 16 72 27Z",
  fold: true,
}

const EARS_DOWN: Ears = {
  l: "M38 36Q16 34 8 54Q24 56 46 44Z",
  lin: "M37 39Q21 39 14 51Q26 52 41 44Z",
  r: "M82 36Q104 34 112 54Q96 56 74 44Z",
  rin: "M83 39Q99 39 106 51Q94 52 79 44Z",
  fold: false,
}

type Face = {
  label: string
  ears: Ears
  brows?: string
  /** Eyes open; otherwise `lids` draws them closed. */
  open: boolean
  lids?: string
  eyeY: number
  eyeR: number
  /** How far the irises look to Lana's left, in SVG units. */
  look: number
  mouth: string
  mouthFill?: string
  tongue?: string
  drool?: boolean
  tear?: boolean
  sniff?: boolean
  zzz?: boolean
  tilt: number
}

const BASE: Face = {
  label: "",
  ears: EARS_UP,
  open: true,
  eyeY: 50,
  eyeR: 4.2,
  look: 1.2,
  mouth: "M52 80q8 4 16 0",
  tilt: 0,
}

const FACES: Record<LanaMood, Face> = {
  waiting: {
    ...BASE,
    label: "waiting by the door",
    tilt: -10,
    look: 1.8,
  },
  asleep: {
    ...BASE,
    label: "asleep",
    ears: EARS_DOWN,
    open: false,
    lids: "M41 50q6 4 12 0M67 50q6 4 12 0",
    mouth: "M54 80q6 3 12 0",
    zzz: true,
  },
  hungry: {
    ...BASE,
    label: "hungry and begging",
    brows: "M41 40q6-5 12-1M67 39q6-4 12 1",
    eyeR: 4.6,
    look: 0,
    tongue: "M56 82q4 11 8 0z",
    drool: true,
  },
  sniffing: {
    ...BASE,
    label: "sniffing around",
    eyeY: 52,
    eyeR: 3.8,
    look: 0,
    mouth: "M54 80q6 3 12 0",
    sniff: true,
    tilt: -4,
  },
  happy: {
    ...BASE,
    label: "happy",
    open: false,
    lids: "M41 52q6-7 12 0M67 52q6-7 12 0",
    mouth: "M50 79q10 14 20 0z",
    mouthFill: "#6b2430",
    tongue: "M54 84q6 7 12 0z",
    tilt: 6,
  },
  sad: {
    ...BASE,
    label: "sad",
    ears: EARS_DOWN,
    brows: "M41 43l11-4M79 43l-11-4",
    eyeY: 51,
    eyeR: 3.6,
    look: 0,
    mouth: "M52 84q8-5 16 0",
    tear: true,
  },
}

const INK = "#2b1d16"

/** Lana's head, drawn for `mood`, `size` pixels square. */
export function Lana({
  mood,
  size = 96,
  className,
}: {
  mood: LanaMood
  size?: number
  className?: string
}) {
  const face = FACES[mood]
  const irisL = 47 + face.look
  const irisR = 73 + face.look
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 -11 120 120"
      role="img"
      aria-label={`Lana the dog, ${face.label}`}
      data-mood={mood}
      className={cn("shrink-0", className)}
    >
      <g transform={`rotate(${face.tilt} 60 60)`}>
        <path
          d={face.ears.l}
          fill="#c98a4b"
          stroke={INK}
          strokeWidth="2.2"
          strokeLinejoin="round"
        />
        <path d={face.ears.lin} fill="#7a4a2a" />
        {face.ears.fold && (
          <path
            d="M28 14L15 23L27 25Z"
            fill="#8e5a30"
            stroke={INK}
            strokeWidth="2"
            strokeLinejoin="round"
          />
        )}
        <path
          d={face.ears.r}
          fill="#c98a4b"
          stroke={INK}
          strokeWidth="2.2"
          strokeLinejoin="round"
        />
        <path d={face.ears.rin} fill="#7a4a2a" />

        <path
          d="M60 20C80 20 90 34 88 50C86 62 76 70 72 84Q60 92 48 84C44 70 34 62 32 50C30 34 40 20 60 20Z"
          fill="#c98a4b"
          stroke={INK}
          strokeWidth="2.2"
          strokeLinejoin="round"
        />
        <path
          d="M38 54Q46 68 52 80L68 80Q74 68 82 54Q72 62 60 62Q48 62 38 54Z"
          fill="#e2b27a"
        />
        <path d="M38 45Q46 36 55 42Q48 42 40 49Z" fill="#4a3426" />
        <path d="M82 45Q74 36 65 42Q72 42 80 49Z" fill="#4a3426" />
        <path d="M49 62Q60 56 71 62L72 78Q60 82 48 78Z" fill="#3a2a22" />
        <path d="M48 78Q60 82 72 78L71 84Q60 92 49 84Z" fill="#a39c95" />

        {face.brows && (
          <path
            d={face.brows}
            fill="none"
            stroke={INK}
            strokeWidth="2.2"
            strokeLinecap="round"
          />
        )}
        {face.open ? (
          <g>
            <ellipse
              cx="47"
              cy={face.eyeY}
              rx="5.8"
              ry="5.2"
              fill="#fff6ea"
              stroke={INK}
              strokeWidth="1.6"
            />
            <ellipse
              cx="73"
              cy={face.eyeY}
              rx="5.8"
              ry="5.2"
              fill="#fff6ea"
              stroke={INK}
              strokeWidth="1.6"
            />
            <circle cx={irisL} cy={face.eyeY} r={face.eyeR} fill="#5a2d1a" />
            <circle cx={irisR} cy={face.eyeY} r={face.eyeR} fill="#5a2d1a" />
            <circle cx={irisL} cy={face.eyeY} r="2" fill="#120a08" />
            <circle cx={irisR} cy={face.eyeY} r="2" fill="#120a08" />
            <circle
              cx={irisL + 1.4}
              cy={face.eyeY - 1.6}
              r="1.4"
              fill="#ffffff"
            />
            <circle
              cx={irisR + 1.4}
              cy={face.eyeY - 1.6}
              r="1.4"
              fill="#ffffff"
            />
          </g>
        ) : (
          <path
            d={face.lids}
            fill="none"
            stroke={INK}
            strokeWidth="2.8"
            strokeLinecap="round"
          />
        )}

        <ellipse cx="60" cy="66" rx="7" ry="5" fill="#1a1210" />
        <ellipse
          cx="57.6"
          cy="64.4"
          rx="2.2"
          ry="1.2"
          fill="#ffffff"
          opacity="0.6"
        />
        <path
          d={face.mouth}
          fill={face.mouthFill ?? "none"}
          stroke="#1a1210"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        {face.tongue && (
          <path
            d={face.tongue}
            fill="#f07a8a"
            stroke="#1a1210"
            strokeWidth="1.4"
            strokeLinejoin="round"
          />
        )}
        {face.drool && <path d="M69 84q3 6 0 9q-3-3 0-9z" fill="#7cc7ee" />}
        {face.tear && <path d="M44 56q3 6 0 9q-3-3 0-9z" fill="#7cc7ee" />}
        {face.sniff && (
          <path
            d="M40 68h-9M41 74h-11M80 68h9M79 74h11"
            stroke={INK}
            strokeWidth="2"
            strokeLinecap="round"
          />
        )}
      </g>
      {face.zzz && (
        <g className="fill-foreground" fontWeight="800">
          <text x="94" y="28" fontSize="15">
            z
          </text>
          <text x="104" y="16" fontSize="11">
            z
          </text>
        </g>
      )}
    </svg>
  )
}

/** Lana with a speech bubble beside her: the line each screen opens with. */
export function LanaSays({
  mood,
  size = 72,
  children,
  className,
}: {
  mood: LanaMood
  size?: number
  children?: ReactNode
  className?: string
}) {
  return (
    <div className={cn("flex items-center gap-2", className)}>
      <Lana mood={mood} size={size} />
      {children && (
        <p className="relative rounded-2xl bg-card px-3 py-2 text-sm leading-snug text-card-foreground shadow-sm before:absolute before:top-1/2 before:-left-1.5 before:size-3 before:-translate-y-1/2 before:rotate-45 before:bg-card">
          {children}
        </p>
      )}
    </div>
  )
}
