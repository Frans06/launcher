import { Leaf, MapPin, PawPrint, Plug, Soup } from "lucide-react"

import { LanaSays } from "@/components/lana"
import { LunchScreen } from "@/components/lunch-screen"
import { MapGuard } from "@/components/place-map"
import { NominationsScreen } from "@/components/nominations-screen"
import { PlacesScreen } from "@/components/places-screen"
import { RestrictionsScreen } from "@/components/restrictions-screen"
import { SignInForm } from "@/components/sign-in-form"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { useServerStatus, type ServerStatus } from "@/hooks/use-server-status"
import { useSessionState, useSignOut, type Member } from "@/hooks/use-session"

function StatusBadge({ status }: { status: ServerStatus | null }) {
  if (status === null) return <Badge variant="outline">Checking…</Badge>
  return status.reachable ? (
    <Badge>Reachable</Badge>
  ) : (
    <Badge variant="destructive">Unreachable</Badge>
  )
}

function statusDetail(status: ServerStatus) {
  if (status.reachable && status.server_time_ms !== null) {
    const time = new Date(status.server_time_ms).toLocaleTimeString()
    return `Server time ${time}`
  }
  return status.error ?? "No answer"
}

function ServerCard() {
  const status = useServerStatus()

  return (
    <div className="flex w-full flex-col gap-3">
      <ServerLana status={status} />
      <Card className="w-full">
        <CardHeader>
          <CardTitle>Server</CardTitle>
          <CardDescription>{status?.server_url ?? "…"}</CardDescription>
          <CardAction>
            <StatusBadge status={status} />
          </CardAction>
        </CardHeader>
        {status && (
          <CardContent className="text-sm text-muted-foreground">
            {statusDetail(status)}
          </CardContent>
        )}
      </Card>
    </div>
  )
}

function ServerLana({ status }: { status: ServerStatus | null }) {
  if (status === null)
    return <LanaSays mood="waiting">Lana is listening for the server…</LanaSays>
  return status.reachable ? (
    <LanaSays mood="happy">Lana fetched a reply. Good girl.</LanaSays>
  ) : (
    <LanaSays mood="sad">Lana threw the ball. Nobody threw it back.</LanaSays>
  )
}

function MemberBar({ member }: { member: Member }) {
  const signOut = useSignOut()

  return (
    <header className="flex w-full flex-col gap-1 px-4 pt-3 pb-2">
      <div className="flex items-center justify-between gap-2">
        <span className="text-xl font-extrabold tracking-tight">luncher</span>
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-xs">
            Signed in as <span className="font-bold">{member.name}</span>
          </span>
          <Button variant="outline" size="sm" onClick={() => signOut.mutate()}>
            Sign out
          </Button>
        </div>
      </div>
      {signOut.error && (
        <p role="alert" className="text-sm text-destructive">
          {signOut.error.message}
        </p>
      )}
    </header>
  )
}

const TABS = [
  { value: "lunch", label: "Lunch", name: "Lunch", Icon: Soup },
  { value: "places", label: "Places", name: "Places", Icon: MapPin },
  {
    value: "nominations",
    label: "Nominations",
    name: "Nominations",
    Icon: PawPrint,
  },
  {
    value: "restrictions",
    label: "Restrictions",
    name: "My Restrictions",
    Icon: Leaf,
  },
  { value: "server", label: "Server", name: "Server", Icon: Plug },
] as const

export function App() {
  const state = useSessionState()

  return (
    <div className="flex h-svh flex-col">
      {state?.status === "signed_out" && (
        <div className="flex flex-1 flex-col items-center gap-3 overflow-y-auto p-4">
          <LanaSays mood="waiting" size={112}>
            Lana has been waiting by the door all morning.
          </LanaSays>
          <SignInForm />
        </div>
      )}
      {state?.status === "signed_in" && (
        <>
          <MemberBar member={state.member} />
          <Tabs defaultValue="lunch" className="min-h-0 w-full flex-1 gap-0">
            <div className="min-h-0 flex-1 overflow-y-auto px-4 pb-4">
              <MapGuard>
                <TabsContent value="lunch">
                  <LunchScreen member={state.member} />
                </TabsContent>
                <TabsContent value="places">
                  <PlacesScreen />
                </TabsContent>
                <TabsContent value="nominations">
                  <NominationsScreen member={state.member} />
                </TabsContent>
                <TabsContent value="restrictions">
                  <RestrictionsScreen />
                </TabsContent>
                <TabsContent value="server">
                  <ServerCard />
                </TabsContent>
              </MapGuard>
            </div>
            <TabsList className="grid h-16! w-full shrink-0 grid-cols-5 gap-0.5 rounded-none border-t-2 border-foreground bg-card p-1">
              {TABS.map(({ value, label, name, Icon }) => (
                <TabsTrigger
                  key={value}
                  value={value}
                  aria-label={name === label ? undefined : name}
                  className="h-full! flex-col gap-0 rounded-xl px-0 text-[11px] font-semibold data-active:bg-secondary data-active:font-extrabold data-active:shadow-none [&_svg:not([class*='size-'])]:size-5"
                >
                  <Icon aria-hidden="true" />
                  {label}
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
        </>
      )}
    </div>
  )
}

export default App
