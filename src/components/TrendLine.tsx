/** 기간별 인원 추이 — 줄 하나짜리 작은 선 그래프. 숫자는 표와 같은 값을 그대로 적는다. */

import { trendPath, trendPoints } from '@/lib/dashboard'
import { won } from '@/lib/format'

const STEP = 66
const HEIGHT = 96
const TOP = 24
const BOTTOM = 66

function clip(s: string): string {
  return s.length > 6 ? `${s.slice(0, 5)}…` : s
}

export function TrendLine({
  labels,
  names,
  counts,
}: {
  labels: string[]
  /** 마우스를 올렸을 때 보여 줄 전체 이름 */
  names: string[]
  counts: (number | null)[]
}) {
  // 기간이 적으면 넓게, 많으면 좁게. 그래도 넘치면 그래프 안에서만 가로로 움직인다.
  const step = Math.max(STEP, Math.min(150, 760 / counts.length))
  const points = trendPoints(counts, step, TOP, BOTTOM)
  const said = names.map((n, i) => `${n} ${counts[i] === null ? '미운영' : `${counts[i]}명`}`)

  return (
    <div className="trend">
      <svg
        width={step * counts.length}
        height={HEIGHT}
        role="img"
        aria-label={`기간별 인원: ${said.join(', ')}`}
      >
        <path d={trendPath(points)} className="trend__line" />
        {points.map((p, i) => (
          <g key={i}>
            <title>{said[i]}</title>
            <rect x={p.x - step / 2} y={0} width={step} height={HEIGHT} fill="transparent" />
            {p.y !== null && <circle cx={p.x} cy={p.y} r={4.5} className="trend__dot" />}
            <text
              x={p.x}
              y={p.y === null ? (TOP + BOTTOM) / 2 : p.y - 10}
              className={p.y === null ? 'trend__off' : 'trend__num'}
            >
              {p.y === null ? '미운영' : won(counts[i]!)}
            </text>
            <text x={p.x} y={HEIGHT - 8} className="trend__label">
              {clip(labels[i])}
            </text>
          </g>
        ))}
      </svg>
    </div>
  )
}
