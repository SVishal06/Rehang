import type { Item, License } from '../../shared/types'
import { maker } from './collections'

export const LICENSES: Record<License, { name: string }> = {
  'public-domain': { name: 'Public domain' },
  cc0: { name: 'CC0, free to reuse' },
  'cc-by': { name: 'CC BY 4.0, free to reuse with credit' },
  'cc-by-sa': { name: 'CC BY-SA 4.0, free to reuse with credit' },
  pexels: { name: 'Pexels licence, free to reuse' },
  unknown: { name: 'No open licence found' }
}

/** The site a photograph was first published on. */
export const host = (i: Item): string => (i.originalUrl.includes('unsplash.com') ? 'Unsplash' : 'Pexels')

/** Who made it, or a plain statement that nobody here knows. */
export const credit = (i: Item): string => i.artist || (i.originalUrl ? `Photographer named on ${host(i)}` : 'Artist unknown')

export interface Credit { name: string; items: Item[] }

/** One entry per artist, A to Z, split by what the licence allows. Every picture appears exactly once. */
export function groupCredits(items: Item[]): { artists: Credit[]; painters: Credit[]; illustrators: Credit[]; photographs: Item[]; unknown: Item[] } {
  const by = (list: Item[]): Credit[] => {
    const m = new Map<string, Item[]>()
    for (const i of list) m.set(maker(i), [...(m.get(maker(i)) ?? []), i])
    return [...m].map(([name, its]) => ({ name, items: its })).sort((a, b) => a.name.localeCompare(b.name))
  }
  const photographs = items.filter((i) => i.originalUrl)
  const rest = items.filter((i) => !i.originalUrl)
  const open = (i: Item): boolean => i.license !== 'unknown'
  const cc = (i: Item): boolean => i.license === 'cc-by' || i.license === 'cc-by-sa'
  return {
    painters: by(rest.filter((i) => i.artist && open(i) && !cc(i))),
    illustrators: by(rest.filter((i) => i.artist && cc(i))),
    artists: by(rest.filter((i) => i.artist && !open(i))),
    photographs,
    unknown: rest.filter((i) => !i.artist)
  }
}
