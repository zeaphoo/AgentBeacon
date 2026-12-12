import { useEffect, useState } from 'react'
import {
  Activity,
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  CircleSlash,
  Clock,
  Hand,
  History,
  Lightbulb,
  Moon,
  RefreshCw,
  Trash2,
  Usb,
} from 'lucide-react'
import { useBeaconStore } from '../store/beacon'
import { useI18n } from '../i18n'
import {
  TONE_CLASSES,
  aggregateLabel,
  capabilitiesForProfile,
  connectionLabel,
  deviceProfileLabel,
  effectLabel,
  effectTone,
  formatAge,
  formatCountdown,
  formatDateTime,
  formatUptime,
  stateLabel,
  stateTone,
} from '../lib/labels'
import { api } from '../lib/api'
import AgentLogo from '../components/AgentLogo'
import DeviceImage from '../components/DeviceImage'
import DeviceFeatures, { DeviceTelemetry } from '../components/DeviceFeatures'
import { resolveLights } from '../lib/lights'
import { agentLogoId } from '../lib/agents'
import { Badge, badgeVariants } from '../components/ui/badge'
import { Button } from '../components/ui/button'
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from '../components/ui/card'
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from '../components/ui/dialog'
import { cn } from '../lib/utils'

const AGGREGATE_ICONS = {
  none: CircleSlash,
  idle: Moon,
  working: Activity,
  waiting: Clock,
  error: AlertTriangle,
}

/// 卡片上直接展示的会话条数，更多内容进弹窗。
const VISIBLE_SESSIONS = 7
/// 弹窗一次读取的内存记录条数（服务端上限 SESSION_HISTORY_CAPACITY）。
const RECENT_SESSIONS_LIMIT = 500

function SessionDetails({ session, language, t, now }) {
  const expired = session.expires_at_ms ? session.expires_at_ms <= now : false
  const expires = session.expires_at_ms
    ? `${formatDateTime(session.expires_at_ms, language)} · ${
        expired
          ? t('dashboard.sessionExpired')
          : formatCountdown(session.expires_at_ms, language, now)
      }`
    : t('dashboard.sessionFieldNone')
  const rows = [
    [t('dashboard.sessionFieldAgent'), session.agent],
    [t('dashboard.sessionFieldId'), session.session],
    [t('dashboard.sessionFieldState'), stateLabel(session.state, t)],
    session.message && [t('dashboard.sessionFieldMessage'), session.message],
    [t('dashboard.sessionFieldCreated'), formatDateTime(session.created_at_ms, language)],
    [t('dashboard.sessionFieldUpdated'), formatDateTime(session.updated_at_ms, language)],
    [t('dashboard.sessionFieldExpires'), expires],
  ].filter(Boolean)

  return (
    <dl className="mt-1.5 grid gap-1 rounded-lg border border-border/60 bg-muted/30 px-2.5 py-2 text-xs sm:grid-cols-[6rem_1fr]">
      {rows.map(([label, value]) => (
        <div key={label} className="contents">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="break-all font-mono text-[11px] text-foreground">{value}</dd>
        </div>
      ))}
    </dl>
  )
}

function RecentSessionRow({ session, mapping, language, t, now, expanded, onToggle }) {
  const expired = session.expires_at_ms ? session.expires_at_ms <= now : false
  return (
    <div className="border-b border-border/60 last:border-b-0">
      <button
        type="button"
        aria-expanded={expanded}
        onClick={onToggle}
        className="flex w-full items-center gap-2 py-1.5 text-left"
      >
        <span
          className={cn(
            badgeVariants({ variant: 'outline' }),
            'min-w-[4rem] justify-center border',
            TONE_CLASSES[stateTone(session.state, mapping)],
          )}
        >
          {stateLabel(session.state, t)}
        </span>
        <AgentLogo id={agentLogoId(session.agent)} className="h-5 w-5" />
        <div className="min-w-0 flex-1">
          <div className="truncate text-sm font-medium">
            {session.agent}
            {expired && (
              <span className="ml-2 text-xs font-normal text-muted-foreground">
                {t('dashboard.sessionExpired')}
              </span>
            )}
          </div>
          <div className="truncate text-xs text-muted-foreground">
            {session.session}
            {session.message ? ` · ${session.message}` : ''}
          </div>
        </div>
        <span className="shrink-0 text-xs text-muted-foreground">
          {formatAge(session.updated_at_ms, language)}
        </span>
        <ChevronDown
          className={cn(
            'h-4 w-4 shrink-0 text-muted-foreground transition-transform',
            expanded && 'rotate-180',
          )}
        />
      </button>
      {expanded && <SessionDetails session={session} language={language} t={t} now={now} />}
    </div>
  )
}

/**
 * 最近会话弹窗：只在打开时读取服务端内存里的记录（不落盘），
 * 每行可展开查看会话 ID、时间与过期等细节。
 */
function RecentSessionsDialog({ total, mapping, now, language, t, children }) {
  const [open, setOpen] = useState(false)
  const [recent, setRecent] = useState(null)
  const [loading, setLoading] = useState(false)
  const [loadError, setLoadError] = useState(null)
  const [expanded, setExpanded] = useState(null)

  useEffect(() => {
    if (!open) return
    let cancelled = false
    setLoading(true)
    setLoadError(null)
    api
      .getSessions(RECENT_SESSIONS_LIMIT)
      .then((data) => {
        if (!cancelled) setRecent(data)
      })
      .catch((err) => {
        if (!cancelled) setLoadError(err.message)
      })
      .finally(() => {
        if (!cancelled) setLoading(false)
      })
    return () => {
      cancelled = true
    }
  }, [open])

  const sessions = recent?.sessions ?? []

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>{children}</DialogTrigger>
      <DialogContent className="max-w-3xl">
        <DialogHeader>
          <DialogTitle>{t('dashboard.allSessionsTitle')}</DialogTitle>
          <DialogDescription>
            {t('dashboard.allSessionsDescription', {
              capacity: recent?.capacity ?? total,
              total: recent?.total ?? total,
            })}
          </DialogDescription>
        </DialogHeader>
        {loading ? (
          <div className="flex min-h-[12rem] items-center justify-center rounded-lg border border-dashed border-border/70 px-4 text-center text-[13px] text-muted-foreground">
            {t('dashboard.allSessionsLoading')}
          </div>
        ) : loadError ? (
          <div className="alert-danger flex min-h-[14rem] items-center justify-center rounded-lg border px-4 py-3 text-center text-sm">
            {t('dashboard.allSessionsError', { error: loadError })}
          </div>
        ) : sessions.length === 0 ? (
          <div className="flex min-h-[12rem] items-center justify-center rounded-lg border border-dashed border-border/70 px-4 text-center text-[13px] text-muted-foreground">
            {t('dashboard.allSessionsEmpty')}
          </div>
        ) : (
          <>
            <div className="max-h-[min(60vh,28rem)] min-h-[10rem] overflow-y-auto pr-1">
              {sessions.map((session) => {
                const key = `${session.agent}:${session.session}`
                return (
                  <RecentSessionRow
                    key={key}
                    session={session}
                    mapping={mapping}
                    language={language}
                    t={t}
                    now={now}
                    expanded={expanded === key}
                    onToggle={() => setExpanded(expanded === key ? null : key)}
                  />
                )
              })}
            </div>
            {recent.total > sessions.length && (
              <p className="text-center text-xs text-muted-foreground">
                {t('dashboard.allSessionsTruncated', { shown: sessions.length })}
              </p>
            )}
          </>
        )}
      </DialogContent>
    </Dialog>
  )
}

function EmptyState({ icon: Icon, title, description }) {
  return (
    <div className="flex flex-col items-center gap-1.5 rounded-lg border border-dashed border-border/70 px-6 py-8 text-center">
      <Icon className="h-6 w-6 text-muted-foreground" />
      <div className="text-sm font-medium">{title}</div>
      <div className="max-w-md text-xs text-muted-foreground">{description}</div>
    </div>
  )
}

export default function Dashboard() {
  const snapshot = useBeaconStore((state) => state.snapshot)
  const loading = useBeaconStore((state) => state.loading)
  const error = useBeaconStore((state) => state.error)
  const load = useBeaconStore((state) => state.load)
  const clearSessions = useBeaconStore((state) => state.clearSessions)
  const scanDevices = useBeaconStore((state) => state.scanDevices)
  const [actionError, setActionError] = useState(null)
  const [scanning, setScanning] = useState(false)
  const [now, setNow] = useState(Date.now())
  const { t, language } = useI18n()
  const manualOverride = snapshot?.override ?? null

  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30_000)
    return () => clearInterval(timer)
  }, [])

  if (!snapshot) {
    return (
      <Card>
        <CardContent className="py-10 text-center text-sm text-muted-foreground">
          {loading ? t('dashboard.connecting') : error || t('dashboard.noData')}
          {!loading && (
            <div className="mt-4">
              <Button variant="outline" size="sm" onClick={() => load()}>
                {t('dashboard.retry')}
              </Button>
            </div>
          )}
        </CardContent>
      </Card>
    )
  }

  const uptimeSeconds = snapshot.service?.started_at_ms
    ? Math.max(0, Math.floor((now - snapshot.service.started_at_ms) / 1000))
    : (snapshot.service?.uptime_secs ?? 0)
  const aggregate = snapshot.aggregate
  const aggregateState = AGGREGATE_ICONS[aggregate] ? aggregate : 'none'
  const AggregateIcon = AGGREGATE_ICONS[aggregateState]
  const sessions = snapshot.sessions ?? []
  const visibleSessions = sessions.slice(0, VISIBLE_SESSIONS)
  const historyLen = Math.max(snapshot.session_history_len ?? 0, sessions.length)
  const devices = snapshot.devices ?? []
  const runtimeById = new Map(devices.map((device) => [device.id, device]))
  const lights = resolveLights(snapshot)
  const connectedDevices = lights.filter((light) => light.connected).length
  const showDeviceImages = snapshot.config?.ui?.show_device_images ?? true

  async function handleClear() {
    try {
      setActionError(null)
      await clearSessions()
    } catch (err) {
      setActionError(err.message)
    }
  }

  async function handleScan() {
    setScanning(true)
    try {
      await scanDevices()
    } catch (err) {
      setActionError(err.message)
    } finally {
      setScanning(false)
    }
  }

  return (
    <div className="space-y-2.5">
      {actionError && (
        <div className="alert-danger rounded-lg border px-4 py-3 text-sm">
          {actionError}
        </div>
      )}

      <Card
        className={cn(
          'aggregate-card',
          `aggregate-${aggregateState}`,
        )}
      >
        <CardHeader className="flex-row flex-wrap items-start justify-between gap-3 space-y-0">
          <div className="flex items-start gap-4">
            <div className="aggregate-icon flex h-11 w-11 shrink-0 items-center justify-center rounded-lg border">
              <AggregateIcon className="h-5 w-5" />
            </div>
            <div>
              <CardDescription>{t('dashboard.aggregateTitle')}</CardDescription>
              <CardTitle className="mt-0.5 text-2xl">
                {aggregateLabel(aggregate, t)}
              </CardTitle>
            </div>
          </div>
          <Badge className={cn('border', TONE_CLASSES[effectTone(snapshot.effect)])}>
            <Lightbulb className="mr-1.5 h-4 w-4" />
            {effectLabel(snapshot.effect, t)}
          </Badge>
        </CardHeader>
        <CardContent className="grid gap-2 pt-2.5 text-[13px] text-muted-foreground sm:grid-cols-3">
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4" />
            {t('dashboard.activeSessions')} {sessions.length}
          </div>
          <div className="flex items-center gap-2">
            <Usb className="h-4 w-4" />
            {t('dashboard.devicesSummary', {
              connected: connectedDevices,
              total: lights.length,
            })}
          </div>
          <div className="flex items-center gap-2">
            <Clock className="h-4 w-4" />
            {t('dashboard.uptime', {
              duration: formatUptime(uptimeSeconds, t),
            })}
          </div>
        </CardContent>
      </Card>

      {snapshot.override && (
        <div
          className={cn(
            'flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-[13px]',
            TONE_CLASSES[effectTone(snapshot.override.effect)],
          )}
        >
          <span>
            {t(
              snapshot.override.device ? 'dashboard.overrideSome' : 'dashboard.overrideAll',
              { effect: effectLabel(snapshot.override.effect, t) },
            )}
          </span>
          <span className="text-xs opacity-80">{t('dashboard.overrideExpires')}</span>
        </div>
      )}

      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0">
          <div>
            <CardTitle className="text-base">{t('dashboard.sessionsTitle')}</CardTitle>
            <CardDescription>{t('dashboard.sessionsDescription')}</CardDescription>
          </div>
          <Dialog>
            <DialogTrigger asChild>
              <Button variant="outline" size="sm" disabled={sessions.length === 0}>
                <Trash2 className="mr-1.5 h-4 w-4" />
                {t('dashboard.clearSessions')}
              </Button>
            </DialogTrigger>
            <DialogContent>
              <DialogHeader>
                <DialogTitle>{t('dashboard.clearTitle')}</DialogTitle>
                <DialogDescription>{t('dashboard.clearDescription')}</DialogDescription>
              </DialogHeader>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="ghost">{t('dashboard.cancel')}</Button>
                </DialogClose>
                <DialogClose asChild>
                  <Button variant="destructive" onClick={handleClear}>
                    {t('dashboard.confirmClear')}
                  </Button>
                </DialogClose>
              </DialogFooter>
            </DialogContent>
          </Dialog>
        </CardHeader>
        <CardContent>
          {sessions.length === 0 ? (
            <EmptyState
              icon={Activity}
              title={t('dashboard.noSessionsTitle')}
              description={t('dashboard.noSessionsDescription')}
            />
          ) : (
            <ul className="divide-y divide-border/70">
              {visibleSessions.map((session) => (
                <li
                  key={`${session.agent}:${session.session}`}
                  className="flex flex-wrap items-center gap-2 py-1.5"
                >
                  <Badge
                    variant="outline"
                    className={cn(
                      'min-w-[4rem] justify-center border',
                      TONE_CLASSES[stateTone(session.state, snapshot.config?.mapping)],
                    )}
                  >
                    {stateLabel(session.state, t)}
                  </Badge>
                  <AgentLogo
                    id={agentLogoId(session.agent)}
                    className="h-5 w-5"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-sm font-medium">{session.agent}</div>
                    <div className="truncate text-xs text-muted-foreground">
                      {session.session}
                      {session.message ? ` · ${session.message}` : ''}
                    </div>
                  </div>
                  <span className="text-xs text-muted-foreground">
                    {formatAge(session.updated_at_ms, language)}
                  </span>
                </li>
              ))}
            </ul>
          )}
          {historyLen > visibleSessions.length && (
            <div className="mt-1.5 flex justify-end border-t border-border/70 pt-2">
              <RecentSessionsDialog
                total={historyLen}
                mapping={snapshot.config?.mapping}
                now={now}
                language={language}
                t={t}
              >
                <Button variant="outline" size="sm">
                  <History className="mr-1.5 h-4 w-4" />
                  {t('dashboard.showAllSessions', { n: historyLen })}
                  <ChevronRight className="ml-1 h-4 w-4" />
                </Button>
              </RecentSessionsDialog>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0">
          <div>
            <CardTitle className="text-base">{t('dashboard.devicesTitle')}</CardTitle>
            <CardDescription>{t('dashboard.devicesDescription')}</CardDescription>
          </div>
          <Button variant="outline" size="sm" onClick={handleScan} disabled={scanning}>
            <RefreshCw className={cn('mr-1.5 h-4 w-4', scanning && 'animate-spin')} />
            {scanning ? t('dashboard.scanning') : t('dashboard.scan')}
          </Button>
        </CardHeader>
        <CardContent>
          {lights.length === 0 ? (
            <EmptyState
              icon={Usb}
              title={t('dashboard.noDevicesTitle')}
              description={t('dashboard.noDevicesDescription')}
            />
          ) : (
            <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
              {lights.map((light) => {
                const runtime = runtimeById.get(light.device)
                // 手动覆盖只在这一台设备上生效时才算“本卡的手动灯效”。
                const manualActive =
                  light.overridden &&
                  manualOverride &&
                  (!manualOverride.device || manualOverride.device === light.device)
                const state = AGGREGATE_ICONS[light.aggregate] ? light.aggregate : 'none'
                const StateIcon = AGGREGATE_ICONS[state]
                const effect = light.effect ?? runtime?.effect ?? 'off'
                return (
                  <div
                    key={light.device}
                    data-testid={`device-${light.device}`}
                    className={cn('aggregate-card rounded-lg border p-2.5', `aggregate-${state}`)}
                  >
                    <div className="flex items-start justify-between gap-2">
                      <div className="flex min-w-0 items-start gap-3">
                        <div className="relative shrink-0">
                          <DeviceImage
                            profile={runtime?.profile ?? light.profile}
                            connected={light.connected}
                            showImage={showDeviceImages}
                            className="h-10 w-10 rounded-md border border-border/60 bg-muted/40"
                          />
                          <span
                            className={cn(
                              'aggregate-icon absolute -bottom-1.5 -right-1.5 flex h-5 w-5 items-center justify-center rounded-full border',
                              `aggregate-${state}`,
                            )}
                          >
                            <StateIcon className="h-3 w-3" />
                          </span>
                        </div>
                        <div className="min-w-0">
                          <div className="truncate text-xs text-muted-foreground">
                            {light.label ??
                              (runtime
                                ? deviceProfileLabel(runtime.profile, runtime.port, t)
                                : light.device)}
                          </div>
                          <div className="text-base font-semibold">
                            {aggregateLabel(light.aggregate, t)}
                          </div>
                        </div>
                      </div>
                      <Badge variant={light.connected ? 'default' : 'secondary'}>
                        {light.connected
                          ? t('dashboard.connected')
                          : t('dashboard.disconnected')}
                      </Badge>
                    </div>

                    <div className="mt-2 flex flex-wrap items-center gap-1.5">
                      <Badge className={cn('border', TONE_CLASSES[effectTone(effect)])}>
                        <Lightbulb className="mr-1 h-3 w-3" />
                        {effectLabel(effect, t)}
                      </Badge>
                      {manualActive && (
                        <Badge
                          variant="outline"
                          className="gap-1"
                          title={t('dashboard.manualHint')}
                        >
                          <Hand className="h-3 w-3" />
                          {t('dashboard.manualBadge')}
                        </Badge>
                      )}
                    </div>

                    <div className="mt-2 space-y-0.5 text-xs text-muted-foreground">
                      <div>
                        {t(
                          ['auto_agent', 'manual_agent'].includes(
                            snapshot.config?.routing?.strategy,
                          )
                            ? 'dashboard.assignedAgents'
                            : 'dashboard.showingAgents',
                          {
                            agents: light.agents?.length
                              ? light.agents.join(', ')
                              : t('dashboard.noAgents'),
                          },
                        )}
                      </div>
                      {runtime ? (
                        <>
                          <div className="truncate">
                            {connectionLabel(runtime.port, t)}
                            <span className="mx-1">·</span>
                            <span className="font-mono">{runtime.port}</span>
                          </div>
                          <DeviceFeatures
                            capabilities={
                              runtime.capabilities ??
                              capabilitiesForProfile(runtime.profile, snapshot.profiles)
                            }
                            className="mt-1"
                          />
                          <DeviceTelemetry device={runtime} className="mt-1" />
                        </>
                      ) : (
                        <div className="truncate">
                          {connectionLabel(light.device, t)}
                          <span className="mx-1">·</span>
                          <span className="font-mono">{light.device}</span>
                        </div>
                      )}
                      {runtime?.last_error && (
                        <div className="text-danger">
                          {t('dashboard.deviceError', { error: runtime.last_error })}
                        </div>
                      )}
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  )
}
