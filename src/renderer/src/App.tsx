import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { flushSync } from 'react-dom'
import type { Item, Result, State } from '../../shared/types'
import { api } from './api'
import { ago, groupItems, hang, search, tint } from './collections'
import { Credits } from './Credits'
import { credit, groupCredits } from './artists'
import { Icon } from './icons'
import { Preview } from './Preview'
import { Settings } from './Settings'
import { WindowButtons } from './WindowButtons'

interface Toast { key: number; text: string; bad?: boolean; undo?: () => Promise<Result> }

type Page = 'library' | 'credits' | 'settings'

const calm = (): boolean => matchMedia('(prefers-reduced-motion: reduce)').matches

/** The library with nothing in it: still loading, could not load, or emptied by hand. */
const Bare = ({ sync, retry }: { sync: State['sync']; retry(): void }): React.JSX.Element => {
  const idle = sync.phase === 'idle'
  if (!idle || (!sync.error && !sync.lastChecked)) return (
    <>
      <div className="head"><h2>Hanging the first pictures</h2><p role="status">This can take a minute on a slow connection.</p></div>
      <ul className="wall" aria-hidden="true">
        {hang(7, 3, false, false).map((p, n) => <li key={n} data-big={p.big} style={{ gridColumn: p.column, gridRow: p.row }}><span className="tile"><span className="pic" /></span></li>)}
      </ul>
    </>
  )
  return (
    <div className="bare">
      <h2>{sync.error ? 'No pictures yet' : 'Your library is empty'}</h2>
      <p>{sync.error ? `${sync.error} Rehang needs the internet to fetch its first pictures.` : 'Check for new wallpapers, or add a collection in Settings.'}</p>
      <button className="primary" onClick={retry}>{sync.error ? 'Try again' : 'Check for new wallpapers'}</button>
    </div>
  )
}

export function App(): React.JSX.Element | null {
  const [state, setState] = useState<State | null>(null)
  const [query, setQuery] = useState('')
  const [openId, setOpenId] = useState<string | null>(null)
  const [page, setPage] = useState<Page>('library')
  const [active, setActive] = useState('')
  const [toast, setToast] = useState<Toast | null>(null)
  const [, tick] = useState(0)
  const main = useRef<HTMLElement>(null)
  const searchBox = useRef<HTMLInputElement>(null)
  const jumping = useRef(false)
  const libraryTop = useRef(0)
  const opener = useRef<{ id: string; el: HTMLElement } | null>(null)
  const [cols, setCols] = useState<2 | 3 | 4>(3)
  const loaded = state !== null

  useEffect(() => {
    void api.getState().then(setState)
    const off = api.onState(setState)
    const t = setInterval(() => tick((n) => n + 1), 60_000)
    return () => { off(); clearInterval(t) }
  }, [])

  useLayoutEffect(() => {
    const el = main.current
    if (!el) return
    const ro = new ResizeObserver(() => {
      const w = el.clientWidth
      setCols(w < 720 ? 2 : w < 1480 ? 3 : 4)
    })
    ro.observe(el)
    return () => ro.disconnect()
  }, [loaded])

  /** Each page opens at its top; going back to the library returns to where you were. */
  const turn = useCallback((to: Page) => {
    if (to === page) return
    if (page === 'library') libraryTop.current = main.current?.scrollTop ?? 0
    flushSync(() => setPage(to))
    main.current?.scrollTo(0, to === 'library' ? libraryTop.current : 0)
  }, [page])

  const items = state?.items
  const q = query.trim()
  const groups = useMemo(() => groupItems(items ?? []), [items])
  const shown = useMemo(() => (q ? [{ id: 'results', name: '', line: '', items: search(items ?? [], q) }] : groups), [q, groups, items])
  const order = useMemo(() => {
    if (page !== 'credits') return shown.flatMap((g) => g.items)
    const c = groupCredits(items ?? [])
    return [...c.artists.flatMap((a) => a.items), ...c.painters.flatMap((a) => a.items), ...c.illustrators.flatMap((a) => a.items), ...c.photographs, ...c.unknown]
  }, [shown, page, items])
  const open = items?.find((i) => i.id === openId)

  const say = useCallback((t: Omit<Toast, 'key'>) => setToast({ ...t, key: Date.now() }), [])
  const run = useCallback(async (p: Promise<Result>, done?: Omit<Toast, 'key'>) => {
    const r = await p.catch((): Result => ({ ok: false, error: 'Something went wrong. Try again.' }))
    if (!r.ok) say({ text: r.error, bad: true })
    else if (done) say(done)
    return r.ok
  }, [say])

  useEffect(() => {
    if (!toast) return
    const t = setTimeout(() => setToast(null), toast.bad || toast.undo ? 8000 : 4000)
    return () => clearTimeout(t)
  }, [toast])

  /** The clicked picture grows into the preview. Keyboard use skips the motion. */
  const show = useCallback((id: string | null, from: HTMLElement | null, animate: boolean) => {
    if (id) opener.current = from && { id, el: from }
    const img = from?.querySelector('img')
    if (!animate || !img || calm() || !document.startViewTransition) { setOpenId(id); return }
    const opening = id !== null
    if (opening) img.style.viewTransitionName = 'picture'
    const vt = document.startViewTransition(() => {
      flushSync(() => setOpenId(id))
      img.style.viewTransitionName = opening ? '' : 'picture'
    })
    void vt.finished.finally(() => { img.style.viewTransitionName = '' })
  }, [])

  const close = useCallback((animate: boolean) => {
    // Back to what was clicked, or to the picture's own place after stepping through others.
    const o = opener.current
    const el = o && o.id === openId && o.el.isConnected ? o.el : openId ? document.getElementById(`t-${openId}`) : null
    el?.scrollIntoView({ block: 'nearest' })
    show(null, el, animate)
    requestAnimationFrame(() => el?.focus({ preventScroll: true }))
  }, [openId, show])

  const jump = useCallback((id: string) => {
    setPage('library'); setQuery(''); setActive(id)
    jumping.current = true
    requestAnimationFrame(() => {
      document.getElementById(`c-${id}`)?.scrollIntoView({ block: 'start' })
      setTimeout(() => { jumping.current = false }, 100)
    })
  }, [])

  useEffect(() => api.onOpen((id) => { setOpenId(null); jump(id) }), [jump])

  useEffect(() => {
    const key = (e: KeyboardEvent): void => {
      if (openId) return
      if ((e.ctrlKey && e.key === 'f') || (e.key === '/' && !(e.target instanceof HTMLInputElement))) {
        e.preventDefault(); setPage('library'); requestAnimationFrame(() => searchBox.current?.select())
      } else if (e.key === 'Escape' && page !== 'library') turn('library')
    }
    addEventListener('keydown', key)
    return () => removeEventListener('keydown', key)
  }, [openId, page, turn])

  const spy = (): void => {
    const el = main.current
    if (!el || jumping.current || page !== 'library') return
    let id = groups[0]?.id ?? ''
    for (const g of groups) {
      const s = document.getElementById(`c-${g.id}`)
      if (s && s.offsetTop - 120 <= el.scrollTop) id = g.id
    }
    if (el.scrollTop > 0 && el.scrollTop + el.clientHeight >= el.scrollHeight - 2) id = groups.at(-1)?.id ?? id
    setActive(id)
  }

  // Pictures arriving or leaving can move another collection under the same scroll position.
  useEffect(spy, [groups, page, q])

  if (!state) return null
  const { sync, currentId } = state
  const current = state.items.find((i) => i.id === currentId)
  const here = page === 'library' && !q ? active || groups[0]?.id : ''

  const remove = (i: Item): void => {
    const at = order.findIndex((x) => x.id === i.id)
    const next = order[at + 1] ?? order[at - 1]
    setOpenId(next && openId ? next.id : null)
    void run(api.remove(i.id), { text: `Removed ${i.title}.`, undo: () => api.restore(i.id) })
  }

  return (
    <div className="app">
      <div className="library" inert={!!open}>
        <nav className="side" aria-label="Collections" data-tauri-drag-region>
          <h1 className="brand" data-tauri-drag-region>Rehang</h1>
          <ul>
            {groups.map((g) => (
              <li key={g.id}>
                <button className="place" aria-current={here === g.id || undefined} onClick={() => jump(g.id)}>
                  <span>{g.name}</span><span className="count">{g.items.length}</span>
                </button>
              </li>
            ))}
          </ul>
          <div className="foot">
            {state.update && <button className="update" onClick={() => void run(api.installUpdate())}>Restart to update<span className="sub">Rehang {state.update} is ready</span></button>}
            <p className="status" role="status" data-bad={!!sync.error && sync.phase === 'idle'}>
              {sync.phase === 'downloading' ? `Downloading ${Math.min(sync.done + 1, sync.total)} of ${sync.total}`
                : sync.phase === 'checking' ? 'Checking GitHub…'
                : sync.error ?? ago(sync.lastChecked)}
            </p>
            <button className="quiet" disabled={sync.phase !== 'idle'} onClick={() => void run(api.checkNow())}>
              {sync.error ? 'Try again' : 'Check for new wallpapers'}
            </button>
            <button className="quiet" aria-current={page === 'credits' || undefined} onClick={() => turn(page === 'credits' ? 'library' : 'credits')}>
              <Icon name="credits" />Credits
            </button>
            <button className="quiet" aria-current={page === 'settings' || undefined} onClick={() => turn(page === 'settings' ? 'library' : 'settings')}>
              <Icon name="sliders" />Settings
            </button>
          </div>
        </nav>

        <header className="top" data-tauri-drag-region>
          <label className="search">
            <Icon name="search" />
            <input ref={searchBox} type="text" placeholder="Search titles, artists, moods" aria-label="Search wallpapers" value={query} spellCheck={false}
              onChange={(e) => { setQuery(e.target.value); setPage('library'); main.current?.scrollTo(0, 0) }}
              onKeyDown={(e) => { if (e.key === 'Escape') { setQuery(''); e.currentTarget.blur() } }} />
            {query && <button className="clear" aria-label="Clear search" onClick={() => { setQuery(''); searchBox.current?.focus() }}><Icon name="close" /></button>}
          </label>
        </header>

        <main ref={main} onScroll={spy} tabIndex={-1}>
          {page === 'settings' ? <Settings state={state} run={run} credits={() => turn('credits')} /> : page === 'credits' ? <Credits items={state.items} open={show} /> : (
            <>
              {q && <p className="found" role="status">{order.length ? `${order.length} ${order.length === 1 ? 'picture matches' : 'pictures match'} “${q}”` : `Nothing matches “${q}”. Try a word like moon, road or Gogh.`}</p>}
              {!state.items.length && <Bare sync={sync} retry={() => void run(api.checkNow())} />}
              {current && !q && (
                <button className="now" onClick={(e) => show(current.id, e.currentTarget, e.detail > 0)}>
                  <span className="say">
                    <span className="label">On your desktop</span>
                    <span className="title" data-long={current.title.length > 24 || undefined}>{current.title}</span>
                    <span className="maker">{credit(current)}</span>
                  </span>
                  <span className="pic" style={tint(current)}><img src={api.image('thumb', current.id)} alt="" draggable={false} /></span>
                </button>
              )}
              {shown.map((g, n) => {
                const places = hang(g.items.length, cols, n % 2 === 1, !!q || g.id === 'arrivals')
                return g.items.length > 0 && (
                <section key={g.id} id={`c-${g.id}`} aria-label={g.name || 'Search results'}>
                  {g.name && <div className="head"><h2>{g.name}</h2><p>{g.line}</p></div>}
                  <ul className="wall">
                    {g.items.map((i, at) => (
                      <li key={i.id} data-big={places[at].big} style={{ gridColumn: places[at].column, gridRow: places[at].row }}>
                        <button id={`t-${i.id}`} className="tile" data-up={i.id === currentId || undefined} onClick={(e) => show(i.id, e.currentTarget, e.detail > 0)}>
                          <span className="pic" style={tint(i)}><img src={api.image('thumb', i.id)} alt="" loading="lazy" decoding="async" draggable={false} /></span>
                          <span className="cap">
                            <span className="name">{i.title}</span>
                            <span className="by">{credit(i)}</span>
                            {i.id === currentId && <span className="on"><Icon name="screen" />On your desktop</span>}
                          </span>
                        </button>
                      </li>
                    ))}
                  </ul>
                </section>
                )
              })}
            </>
          )}
        </main>
      </div>

      {open && <Preview item={open} state={state} order={order} go={setOpenId} close={close} run={run} remove={remove} from={page === 'credits' ? 'Credits' : 'Library'} more={(name) => { setOpenId(null); setPage('library'); setQuery(name); main.current?.scrollTo(0, 0) }} />}

      <WindowButtons />

      <div className="toasts" role="status">
        {toast && (
          <div className="toast" key={toast.key} data-bad={toast.bad}>
            <span>{toast.text}</span>
            {toast.undo && <button onClick={() => { const u = toast.undo!; setToast(null); void run(u()) }}>Undo</button>}
          </div>
        )}
      </div>
    </div>
  )
}
