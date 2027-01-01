import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { CollectionId, Fit, Item, Result, State } from '../../shared/types'
import { api } from './api'
import { COLLECTIONS, maker } from './collections'
import { credit, host, LICENSES } from './artists'
import { Icon } from './icons'

const FITS: { id: Fit; name: string }[] = [
  { id: 'fill', name: 'Fill' }, { id: 'fit', name: 'Fit' }, { id: 'stretch', name: 'Stretch' }, { id: 'center', name: 'Centre' }
]

interface Props {
  item: Item; state: State; order: Item[]
  go(id: string): void
  close(animate: boolean): void
  run(p: Promise<Result>, done?: { text: string; undo?: () => Promise<Result> }): Promise<boolean>
  remove(i: Item): void
  /** Shows everything in the library by one artist. */
  more(name: string): void
  /** The page the back button returns to. */
  from: string
}

export function Preview({ item, state, order, go, close, run, remove, more, from }: Props): React.JSX.Element {
  const { screen } = state
  const [fit, setFit] = useState<Fit>(state.settings.fit)
  const [applied, setApplied] = useState<Fit>(state.settings.fit)
  const [busy, setBusy] = useState(false)
  const [full, setFull] = useState(false)
  const [ready, setReady] = useState('')
  const primary = useRef<HTMLButtonElement>(null)
  const root = useRef<HTMLDivElement>(null)
  const frame = useRef<HTMLDivElement>(null)

  // Keeps the caption lined up with the edges of the picture at any window shape.
  useLayoutEffect(() => {
    const el = frame.current!
    const sync = (): void => root.current?.style.setProperty('--frame', `${el.offsetWidth}px`)
    const ro = new ResizeObserver(sync)
    ro.observe(el); sync()
    return () => ro.disconnect()
  }, [])

  const at = order.findIndex((i) => i.id === item.id)
  const prev = order[at - 1], next = order[at + 1]
  const isUp = state.currentId === item.id && fit === applied
  const name = maker(item)
  const others = name ? state.items.filter((i) => maker(i) === name).length - 1 : 0
  const soft = item.width < screen.width && fit !== 'center'

  const set = async (): Promise<void> => {
    if (busy || isUp) return
    setBusy(true)
    const ok = await run(api.apply(item.id, fit), { text: `${item.title} is on your desktop.`, undo: () => api.undo() })
    if (ok) setApplied(fit)
    setBusy(false)
  }

  useEffect(() => { primary.current?.focus({ preventScroll: true }) }, [])
  useEffect(() => api.onFullscreen(setFull), [])
  useEffect(() => () => { void api.setFullscreen(false) }, [])

  useEffect(() => {
    const key = (e: KeyboardEvent): void => {
      const field = e.target instanceof HTMLSelectElement || (e.target instanceof HTMLInputElement && e.target.type === 'radio')
      if (e.key === 'Escape') { e.preventDefault(); if (full) void api.setFullscreen(false); else close(false) }
      else if (field || e.ctrlKey || e.altKey) return
      else if (e.key === 'ArrowLeft' && prev) go(prev.id)
      else if (e.key === 'ArrowRight' && next) go(next.id)
      else if (e.key.toLowerCase() === 'f') void api.setFullscreen(!full)
    }
    addEventListener('keydown', key)
    return () => removeEventListener('keydown', key)
  })

  const style: React.CSSProperties = fit === 'center'
    ? { width: `${(item.width / screen.width) * 100}%`, height: `${(item.height / screen.height) * 100}%`, objectFit: 'fill' }
    : { width: '100%', height: '100%', objectFit: fit === 'fill' ? 'cover' : fit === 'fit' ? 'contain' : 'fill' }

  return (
    <div ref={root} className="preview" role="dialog" aria-modal="true" aria-label={item.title} data-full={full} style={{ '--ratio': screen.width / screen.height } as React.CSSProperties}>
      <div className="bar" data-tauri-drag-region><button className="quiet" onClick={(e) => close(e.detail > 0)}><Icon name="back" />{from}</button></div>

      <div className="stage">
        <button className="step" aria-label="Previous picture" disabled={!prev} onClick={() => prev && go(prev.id)}><Icon name="back" /></button>
        <div ref={frame} className="frame" data-up={isUp || undefined} onDoubleClick={() => void api.setFullscreen(!full)}>
          <img key={`t${item.id}`} src={api.image('thumb', item.id)} alt="" style={style} draggable={false} />
          <img key={item.id} className="sharp" data-ready={ready === item.id} src={api.image('full', item.id)} alt={item.note || item.title} style={style} draggable={false} onLoad={() => setReady(item.id)} />
        </div>
        <button className="step" aria-label="Next picture" disabled={!next} onClick={() => next && go(next.id)}><Icon name="next" /></button>
      </div>

      <div className="plate">
        <div className="about">
          <h2>{item.title}</h2>
          <p className="credit">{credit(item)}{others > 0 && <button className="link" onClick={() => more(name)}>{others} more by this artist</button>}</p>
          {item.note && <p className="note">{item.note}</p>}
          <p className="facts">
            <span>{LICENSES[item.license].name}</span>
            <span className="num">{item.width} × {item.height}{soft && ', smaller than your screen so it may look soft'}</span>
            {item.sourceUrl && <button className="link" onClick={() => void api.openSource(item.id)}>Where it was found<Icon name="out" /></button>}
            {item.originalUrl && <button className="link" onClick={() => void api.openSource(item.id, true)}>Photographer’s page on {host(item)}<Icon name="out" /></button>}
          </p>
        </div>

        <div className="act">
          {item.arrival ? (
            <label className="keep">Keep in
              <select value="" onChange={(e) => {
                const c = COLLECTIONS.find((x) => x.id === e.target.value)
                if (c) void run(api.keep(item.id, c.id as CollectionId), { text: `Kept in ${c.name}.` })
              }}>
                <option value="" disabled>Choose a collection</option>
                {COLLECTIONS.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select>
            </label>
          ) : null}
          <fieldset className="fits">
            <legend className="sr">How the picture fits the screen</legend>
            {FITS.map((f) => (
              <label key={f.id}><input type="radio" name="fit" checked={fit === f.id} onChange={() => setFit(f.id)} /><span>{f.name}</span></label>
            ))}
          </fieldset>
          <div className="buttons">
            <button className="round" title="Remove from library" aria-label="Remove from library" onClick={(e) => { if (e.detail < 2) remove(item) }}><Icon name="bin" /></button>
            <button className="round" title="Preview full screen (F)" aria-label="Preview full screen" onClick={() => void api.setFullscreen(true)}><Icon name="expand" /></button>
            <button ref={primary} className="primary" data-up={isUp || undefined} aria-disabled={isUp || busy} onClick={() => void set()}>
              {isUp ? <><Icon name="check" />On your desktop</> : busy ? 'Setting…' : 'Set as wallpaper'}
            </button>
          </div>
        </div>
      </div>
      {full && <p className="hint">Press Esc to go back</p>}
    </div>
  )
}
