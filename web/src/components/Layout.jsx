import { useEffect } from 'react'
import { NavLink, Outlet } from 'react-router-dom'
import {
  Languages,
  LayoutDashboard,
  Lightbulb,
  Monitor,
  Moon,
  Plug,
  Settings,
  Sun,
  Usb,
} from 'lucide-react'
import { useBeaconStore } from '../store/beacon'
import { usePreferencesStore } from '../store/preferences'
import { useBeaconPolling } from '../hooks/useBeaconPolling'
import { useI18n } from '../i18n'
import { cn } from '../lib/utils'
import { Badge } from '../components/ui/badge'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
} from '../components/ui/select'
import BeaconLogo from '../components/BeaconLogo'
import IntegrationOnboarding from '../components/IntegrationOnboarding'
import { resolveLights } from '../lib/lights'

const NAV = [
  { to: '/', labelKey: 'nav.dashboard', icon: LayoutDashboard },
  { to: '/control', labelKey: 'nav.control', icon: Lightbulb },
  { to: '/agents', labelKey: 'nav.agents', icon: Plug },
  { to: '/settings', labelKey: 'nav.settings', icon: Settings },
]

export default function Layout() {
  const snapshot = useBeaconStore((state) => state.snapshot)
  const connected = useBeaconStore((state) => state.connected)
  const load = useBeaconStore((state) => state.load)
  const theme = usePreferencesStore((state) => state.theme)
  const setTheme = usePreferencesStore((state) => state.setTheme)
  const setLanguage = usePreferencesStore((state) => state.setLanguage)
  const { t, language } = useI18n()

  useBeaconPolling()

  useEffect(() => {
    if (!snapshot) load()
  }, [snapshot, load])

  const lights = resolveLights(snapshot)
  const connectedDevices = lights.filter((light) => light.connected).length
  const deviceTone =
    !snapshot || lights.length === 0
      ? 'text-muted-foreground'
      : connectedDevices === lights.length
        ? 'text-success'
        : connectedDevices === 0
          ? 'text-danger'
          : 'text-warning'
  const deviceLabel = snapshot
    ? t('header.deviceCount', { connected: connectedDevices, total: lights.length })
    : t('header.deviceNone')
  const deviceTitle = connected ? t('header.deviceTitleLive') : t('header.deviceTitleStale')

  return (
    // 滚动交给 document，不要改成“固定顶栏 + 内容区独立滚动”。
    //
    // 实测（WebKitGTK 2.52 / 1200×800 / dpr2 / 软件光栅化，/settings）：
    //   document 滚动 + 40px 吸顶栏： 58.5fps，0~6 帧超 20ms
    //   document 滚动 + 顶栏不吸顶： 62.0fps，0 帧超预算
    //   main{overflow-y:auto} 内滚动： 11.2fps，p50=85ms（每帧全量重绘，opaque /
    //     will-change / contain 都无效；硬件合成下才快，纯软件渲染没救）
    // 所以这里保持“文档滚动 + 窄吸顶栏”，顶栏高度也不要再加大（成本随条带高度线性上升）。
    <div className="min-h-screen">
      {/* 吸顶栏：WebKit 每帧都要重绘吸顶元素，宽度全屏、高度要当预算花。 */}
      <header className="sticky top-0 z-40 border-b border-border/70 bg-background">
        <div className="mx-auto flex h-10 max-w-6xl items-center gap-3 overflow-hidden px-4">
          <div className="flex shrink-0 items-center gap-2">
            <BeaconLogo className="h-7 w-7 shrink-0" />
            <div className="hidden items-baseline gap-2 md:flex">
              <span className="text-sm font-semibold tracking-tight">AgentBeacon</span>
              <span className="hidden text-[11px] text-muted-foreground lg:inline">
                {t('app.tagline')}
              </span>
            </div>
          </div>

          <nav className="flex shrink-0 items-center gap-0.5 rounded-lg border border-border/70 bg-card/60 p-0.5">
            {NAV.map(({ to, labelKey, icon: Icon }) => (
              <NavLink
                key={to}
                to={to}
                end={to === '/'}
                className={({ isActive }) =>
                  cn(
                    'flex items-center gap-1.5 rounded-md px-2.5 py-1 text-[13px] transition-colors',
                    isActive
                      ? 'bg-primary/15 text-primary'
                      : 'text-muted-foreground hover:bg-accent hover:text-foreground',
                  )
                }
              >
                <Icon className="h-3.5 w-3.5" />
                {t(labelKey)}
              </NavLink>
            ))}
          </nav>

          <div className="ml-auto flex shrink-0 items-center gap-2">
            <Badge
              variant="outline"
              className={cn('gap-1 px-2 py-0 text-[11px] font-normal', deviceTone)}
              title={deviceTitle}
            >
              <Usb className="h-3 w-3" />
              {deviceLabel}
            </Badge>
            <Select value={language} onValueChange={setLanguage}>
              <SelectTrigger
                className="h-7 w-auto gap-1 border-input bg-transparent px-1.5 text-muted-foreground shadow-none hover:bg-accent hover:text-accent-foreground [&>span]:hidden"
                title={t('header.language')}
                aria-label={t('header.language')}
              >
                <Languages className="h-4 w-4 shrink-0" />
              </SelectTrigger>
              <SelectContent className="min-w-0">
                <SelectItem value="zh">{t('header.languageZh')}</SelectItem>
                <SelectItem value="en">{t('header.languageEn')}</SelectItem>
              </SelectContent>
            </Select>
            <Select value={theme} onValueChange={setTheme}>
              <SelectTrigger
                className="h-7 w-auto gap-1 border-input bg-transparent px-1.5 text-muted-foreground shadow-none hover:bg-accent hover:text-accent-foreground [&>span]:hidden"
                title={t('header.theme')}
                aria-label={t('header.theme')}
              >
                {theme === 'system' ? (
                  <Monitor className="h-4 w-4 shrink-0" />
                ) : theme === 'light' ? (
                  <Sun className="h-4 w-4 shrink-0" />
                ) : (
                  <Moon className="h-4 w-4 shrink-0" />
                )}
              </SelectTrigger>
              <SelectContent className="min-w-0">
                <SelectItem value="system">{t('header.themeSystem')}</SelectItem>
                <SelectItem value="light">{t('header.themeLight')}</SelectItem>
                <SelectItem value="dark">{t('header.themeDark')}</SelectItem>
              </SelectContent>
            </Select>
          </div>
        </div>
      </header>

      <main className="mx-auto max-w-6xl px-4 py-4">
        <Outlet />
      </main>

      <IntegrationOnboarding />
    </div>
  )
}
