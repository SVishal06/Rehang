import { useMemo } from 'react'
import type { Item } from '../../shared/types'
import { api } from './api'
import { tint } from './collections'
import { credit, groupCredits, type Credit } from './artists'
import { Icon } from './icons'

type Open = (id: string, from: HTMLElement, animate: boolean) => void

const Thumb = ({ item, open }: { item: Item; open: Open }): React.JSX.Element => (
  <button id={`t-${item.id}`} className="mini" aria-label={`${item.title}, ${credit(item)}`} title={item.title} onClick={(e) => open(item.id, e.currentTarget, e.detail > 0)}>
    <span className="pic" style={tint(item)}><img src={api.image('thumb', item.id)} alt="" loading="lazy" decoding="async" draggable={false} /></span>
  </button>
)

const People = ({ list, open }: { list: Credit[]; open: Open }): React.JSX.Element => (
  <ul className="people">
    {list.map((a) => (
      <li key={a.name}>
        <div className="who"><h4>{a.name}</h4><p>{a.items.map((i) => i.title).join(', ')}</p></div>
        <div className="minis">{a.items.map((i) => <Thumb key={i.id} item={i} open={open} />)}</div>
      </li>
    ))}
  </ul>
)

export function Credits({ items, open }: { items: Item[]; open: Open }): React.JSX.Element {
  const g = useMemo(() => groupCredits(items), [items])
  const repos = useMemo(() => {
    const n = new Map<string, number>()
    for (const i of items) if (i.repo) n.set(i.repo, (n.get(i.repo) ?? 0) + 1)
    return [...n].sort((a, b) => b[1] - a[1])
  }, [items])
  const free = items.filter((i) => i.license !== 'unknown').length

  return (
    <div className="credits">
      <h2>Credits</h2>
      <p className="lede">These pictures belong to the people who made them. {free === items.length ? 'All of them are in the public domain or openly licensed.' : `${free} of ${items.length} are in the public domain or openly licensed. No open licence was found for the rest, so enjoy them on your own desktop and ask the artist before any other use.`}</p>

      {g.artists.length > 0 && <section>
        <h3>Artists</h3>
        <p>Named as the collection names them, which can be the person who shared a picture. No open licence found.</p>
        <People list={g.artists} open={open} />
      </section>}

      {g.painters.length > 0 && <section>
        <h3>Painters</h3>
        <p>Public domain or CC0, according to the gallery they came from.</p>
        <People list={g.painters} open={open} />
      </section>}

      {g.illustrators.length > 0 && <section>
        <h3>Illustrators</h3>
        <p>Free to reuse with credit, under CC BY-SA 4.0 (creativecommons.org/licenses/by-sa/4.0). Falling Star is under CC BY 4.0 (creativecommons.org/licenses/by/4.0). Some files are converted to JPEG.</p>
        <People list={g.illustrators} open={open} />
      </section>}

      {g.photographs.length > 0 && <section>
        <h3>Openly licensed photographs</h3>
        <p>Public domain, CC0 or Pexels licence, according to the elementary and Pop!_OS wallpaper collections.</p>
        <ul className="people">
          {g.photographs.map((i) => (
            <li key={i.id}>
              <div className="who"><h4>{i.title}</h4><p>{credit(i)}</p><button className="link" onClick={() => void api.openSource(i.id, true)}>Photographer’s page<Icon name="out" /></button></div>
              <div className="minis"><Thumb item={i} open={open} /></div>
            </li>
          ))}
        </ul>
      </section>}

      {g.unknown.length > 0 && <section>
        <h3>Artist unknown</h3>
        <p>The collections these came from don’t say who made them. Most previews link to where the picture was found.</p>
        <div className="many">{g.unknown.map((i) => <Thumb key={i.id} item={i} open={open} />)}</div>
      </section>}

      {repos.length > 0 && <section>
        <h3>Collections</h3>
        <p>People who gathered the pictures and keep them on GitHub.</p>
        <ul className="repos">
          {repos.map(([repo, n]) => (
            <li key={repo}><button className="link" onClick={() => void api.openRepo(repo)}>{repo}<Icon name="out" /></button><span className="num">{n} {n === 1 ? 'picture' : 'pictures'}</span></li>
          ))}
        </ul>
      </section>}
    </div>
  )
}
