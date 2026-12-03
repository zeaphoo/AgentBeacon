/**
 * 品牌标识。
 *
 * 早先用 `logo.svg`（376KB、20 条 path、约两万段曲线）直接内联成图片：WebKit 每次重绘
 * 吸顶栏都要按设备像素重新栅格化这张超复杂矢量图，4K/2x 下能吃掉 5~6fps。
 * 现在改用 96px 位图（覆盖到 dpr 2.4），视觉一致但绘制成本几乎为零。
 */
export default function BeaconLogo({ className = 'h-9 w-9' }) {
  return (
    <img
      src="/logo-96.png"
      width={96}
      height={96}
      alt=""
      aria-hidden="true"
      draggable="false"
      decoding="async"
      className={className}
    />
  )
}
