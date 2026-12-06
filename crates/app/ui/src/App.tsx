import { useState } from "react"

import { LunchScreen } from "@/components/lunch-screen"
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
import { useSession, type Member } from "@/hooks/use-session"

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
  )
}

function MemberBar({
  member,
  onSignOut,
}: {
  member: Member
  onSignOut: () => Promise<string | null>
}) {
  const [error, setError] = useState<string | null>(null)

  return (
    <div className="flex w-full flex-col gap-1">
      <div className="flex items-center justify-between gap-2">
        <span className="truncate text-sm">
          Signed in as <span className="font-medium">{member.name}</span>
        </span>
        <Button
          variant="outline"
          size="sm"
          onClick={async () => setError(await onSignOut())}
        >
          Sign out
        </Button>
      </div>
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
    </div>
  )
}

export function App() {
  const { state, signIn, signOut, signedOut } = useSession()

  return (
    <div className="flex min-h-svh flex-col items-start gap-3 p-4">
      {state?.status === "signed_out" && <SignInForm onSignIn={signIn} />}
      {state?.status === "signed_in" && (
        <>
          <MemberBar member={state.member} onSignOut={signOut} />
          <Tabs defaultValue="lunch" className="w-full">
            <TabsList>
              <TabsTrigger value="lunch">Lunch</TabsTrigger>
              <TabsTrigger value="places">Places</TabsTrigger>
              <TabsTrigger value="nominations">Nominations</TabsTrigger>
              <TabsTrigger value="restrictions">My Restrictions</TabsTrigger>
              <TabsTrigger value="server">Server</TabsTrigger>
            </TabsList>
            <TabsContent value="lunch">
              <LunchScreen member={state.member} onSignedOut={signedOut} />
            </TabsContent>
            <TabsContent value="places">
              <PlacesScreen onSignedOut={signedOut} />
            </TabsContent>
            <TabsContent value="nominations">
              <NominationsScreen
                member={state.member}
                onSignedOut={signedOut}
              />
            </TabsContent>
            <TabsContent value="restrictions">
              <RestrictionsScreen onSignedOut={signedOut} />
            </TabsContent>
            <TabsContent value="server">
              <ServerCard />
            </TabsContent>
          </Tabs>
        </>
      )}
    </div>
  )
}

export default App
