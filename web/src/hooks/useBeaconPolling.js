import { useEffect } from 'react'
import { api } from '../lib/api'
import { useBeaconStore } from '../store/beacon'

/// 前台轮询间隔：数据源本身是 5 秒心跳，1 秒足够跟手。
export const VISIBLE_INTERVAL_MS = 1_000
/// 标签页在后台时降频，别为看不见的界面发请求。
export const HIDDEN_INTERVAL_MS = 5_000
/// 出错后的最小/最大退避。
export const MIN_BACKOFF_MS = 1_000
export const MAX_BACKOFF_MS = 8_000
/// 单次请求的上限。
///
/// `fetch` 不会自己超时：服务重启、或 WebKit 的网络进程卡住时，那条连接可能既不
/// 复位也不报错，Promise 就一直悬着，后面的 `schedule()` 也就不再执行——界面看起来
/// “卡死”了，其实 JS 还活着，只是没人再发下一个请求。给它一个上限，超时就当失败，
/// 走退避重试，页面自己会活过来。
export const REQUEST_TIMEOUT_MS = 5_000

/// 轮询 `/api/v1/state`，用 ETag 做条件请求（没变就是 304，不传快照）。
///
/// 相比 SSE：不占浏览器同域连接槽位、不需要重连/心跳逻辑，断线也天然自愈。
///
/// **只有一条轮询链。** 任何时刻最多一个请求在飞，`schedule()` 只负责“下一次什么时候
/// 跑”。以前没有这个闸门：`visibilitychange` 会在上一轮还没回来时又 `poll()` 一次，
/// 两个响应各自写一遍 store（两次整页复渲染），共享的 `etag` 也会被先后覆写；请求
/// 一旦卡住不再自己结束，每切一次前后台就多挂一个永不 settle 的 fetch，在 WebKit 的
/// 网络进程里越积越多。桌面窗口反复隐藏/显示正好是最容易触发它的地方。
export function useBeaconPolling() {
  const setSnapshot = useBeaconStore((state) => state.setSnapshot)
  const setConnected = useBeaconStore((state) => state.setConnected)

  useEffect(() => {
    let stopped = false
    /// 下一次轮询的定时器。
    let wake = null
    /// 当前在飞的请求；非空时不再起第二个。
    let inflight = null
    let etag = null
    let backoff = MIN_BACKOFF_MS

    const isHidden = () => typeof document !== 'undefined' && document.hidden

    const schedule = (delay) => {
      clearTimeout(wake)
      if (stopped) {
        wake = null
        return
      }
      wake = setTimeout(poll, delay)
    }

    const nextDelay = () => (isHidden() ? HIDDEN_INTERVAL_MS : VISIBLE_INTERVAL_MS)

    async function poll() {
      wake = null
      // 上一轮还在飞就跳过这次调度：它结束时一定会自己 schedule 下一轮，循环不会断。
      if (stopped || inflight) return

      const controller = new AbortController()
      inflight = controller
      const timeout = setTimeout(() => controller.abort(), REQUEST_TIMEOUT_MS)
      try {
        const result = await api.getStateIfChanged(etag, { signal: controller.signal })
        if (stopped) return
        if (!result.notModified) {
          etag = result.etag
          setSnapshot(result.snapshot)
        }
        setConnected(true)
        backoff = MIN_BACKOFF_MS
        schedule(nextDelay())
      } catch {
        if (stopped) return
        setConnected(false)
        schedule(backoff)
        backoff = Math.min(backoff * 2, MAX_BACKOFF_MS)
      } finally {
        clearTimeout(timeout)
        if (inflight === controller) inflight = null
      }
    }

    // 从后台切回前台时立刻拉一次，不用等下一个周期。在飞的那一轮会自己接上。
    const onVisibility = () => {
      if (isHidden()) return
      clearTimeout(wake)
      poll()
    }
    if (typeof document !== 'undefined') {
      document.addEventListener('visibilitychange', onVisibility)
    }
    poll()

    return () => {
      stopped = true
      clearTimeout(wake)
      // 卸载/重启 effect 时把在飞的请求也收掉，别让它回来再写一次 store。
      inflight?.abort()
      if (typeof document !== 'undefined') {
        document.removeEventListener('visibilitychange', onVisibility)
      }
    }
  }, [setSnapshot, setConnected])
}
