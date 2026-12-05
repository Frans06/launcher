import { Badge } from "@/components/ui/badge"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { useServerStatus, type ServerStatus } from "@/hooks/use-server-status"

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

export function App() {
  const status = useServerStatus()

  return (
    <div className="flex min-h-svh items-start p-4">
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

export default App
