import type { CollectionId, Item } from '../../shared/types'

export const COLLECTIONS: { id: CollectionId; name: string; line: string }[] = [
  { id: 'out', name: 'Setting out', line: 'Roads, bridges and launches.' },
  { id: 'light', name: 'A light left on', line: 'Lamps, windows and campfires in the dark.' },
  { id: 'sky', name: 'Under a big sky', line: 'Small figures, long distances.' },
  { id: 'holding', name: 'Holding on', line: 'Things that stayed where they were.' },
  { id: 'still', name: 'Stillness', line: 'Quiet water, slow light.' },
  { id: 'words', name: 'Worth remembering', line: 'Short thoughts to keep in view.' }
]

export interface Group { id: string; name: string; line: string; items: Item[] }

export function groupItems(items: Item[]): Group[] {
  const arrivals = items.filter((i) => i.arrival).sort((a, b) => b.addedAt - a.addedAt)
  const groups: Group[] = COLLECTIONS.map((c) => ({ ...c, items: items.filter((i) => !i.arrival && i.collection === c.id) }))
  if (arrivals.length) groups.unshift({ id: 'arrivals', name: 'New arrivals', line: 'Found on GitHub since you last looked. Keep the ones you like.', items: arrivals })
  return groups.filter((g) => g.items.length)
}

export function search(items: Item[], q: string): Item[] {
  const words = q.toLowerCase().split(/\s+/).filter(Boolean)
  return items.filter((i) => {
    const hay = `${i.title} ${i.artist} ${i.note} ${COLLECTIONS.find((c) => c.id === i.collection)?.name ?? ''}`.toLowerCase()
    return words.every((w) => hay.includes(w))
  })
}

/** The artist without the year or the work it was made for: "Claude Monet, 1872" → "Claude Monet". */
export const maker = (i: Item): string => i.artist.split(',')[0]

export interface Place { column: string; row: string; big?: boolean }

/**
 * Hangs pictures on a 12-track wall with no gaps at the end: one large picture beside small ones, then plain rows.
 * Long collections get a second large picture on the other side. `plain` keeps every picture the same size.
 */
export function hang(count: number, cols: 2 | 3 | 4, flip: boolean, plain: boolean): Place[] {
  const out: Place[] = []
  const unit = 12 / cols
  let row = 1
  if (plain) return Array.from({ length: count }, (_, i) => ({ column: `${(i % cols) * unit + 1} / span ${unit}`, row: `${Math.floor(i / cols) + 1}` }))

  const line = (n: number): void => {
    for (let i = 0; i < n; i++) out.push({ column: `${(i * 12) / n + 1} / span ${12 / n}`, row: `${row}` })
    row++
  }
  const block = cols === 2 ? 1 : 1 + 2 * (cols - 2)
  const feature = (right: boolean): void => {
    if (cols === 2) { line(1); return }
    out.push({ column: right ? `${13 - unit * 2} / span ${unit * 2}` : `1 / span ${unit * 2}`, row: `${row} / span 2`, big: true })
    for (let r = 0; r < 2; r++) for (let c = 0; c < cols - 2; c++) out.push({ column: `${(right ? 0 : unit * 2) + c * unit + 1} / span ${unit}`, row: `${row + r}` })
    row += 2
  }

  // Two columns only need a large picture when the count is odd.
  let features = cols === 2 ? count % 2 : count < block || count === block + 1 ? 0 : count >= 2 * block + 2 * cols && count !== 2 * block + 1 ? 2 : 1
  let left = count - features * block
  const lines: number[] = []
  while (left > 0) {
    // A lone picture at the end would look left over, so the last two rows share.
    const n = left === cols + 1 ? cols - 1 : Math.min(cols, left)
    lines.push(n); left -= n
  }
  if (features) { feature(flip); features-- }
  const half = Math.ceil(lines.length / 2)
  lines.slice(0, half).forEach(line)
  if (features) feature(!flip)
  lines.slice(half).forEach(line)
  return out
}

export const tint = (i: Item | undefined): React.CSSProperties =>
  ({ '--h': i?.hue ?? 250, '--c': i ? Math.min(i.chroma * 0.8, 0.062) : 0.012 }) as React.CSSProperties

export function ago(t: number | null, now = Date.now()): string {
  if (!t) return 'Not checked yet'
  const m = Math.floor((now - t) / 60_000)
  if (m < 1) return 'Checked just now'
  if (m < 60) return `Checked ${m} min ago`
  if (m < 1440) return `Checked ${Math.floor(m / 60)} hr ago`
  const d = Math.floor(m / 1440)
  return `Checked ${d} day${d === 1 ? '' : 's'} ago`
}
