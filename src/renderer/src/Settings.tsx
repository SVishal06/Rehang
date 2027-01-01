import { useState } from 'react'
import type { Result, State } from '../../shared/types'
import { api } from './api'
import { Icon } from './icons'

const EVERY = [[1, 'Every hour'], [6, 'Every 6 hours'], [24, 'Once a day'], [168, 'Once a week']] as const

export function Settings({ state, credits, run }: { state: State; credits(): void; run(p: Promise<Result>, done?: { text: string }): Promise<boolean> }): React.JSX.Element {
  const [repo, setRepo] = useState('')
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const s = state.settings

  const add = async (e: React.FormEvent): Promise<void> => {
    e.preventDefault()
    if (busy) return
    setBusy(true); setError('')
    const r = await api.addSource(repo).catch((): Result => ({ ok: false, error: 'Something went wrong. Try again.' }))
    if (r.ok) setRepo(''); else setError(r.error)
    setBusy(false)
  }

  return (
    <div className="settings">
      <h2>Settings</h2>

      <section>
        <div className="why">
          <h3>Where new wallpapers come from</h3>
          <p>These GitHub collections are checked for pictures added since the last visit. Anything at least 1920 pixels wide shows up in New arrivals.</p>
        </div>
        <div>
        <ul className="sources">
          {state.sources.map((x) => (
            <li key={x.repo}>
              <label className="row">
                <input type="checkbox" checked={x.enabled} onChange={(e) => void run(api.setSourceEnabled(x.repo, e.target.checked))} />
                <span className="what"><span>{x.repo}</span>{x.prefix && <span className="sub">{x.prefix}</span>}{x.lastError && <span className="sub bad">{x.lastError}</span>}</span>
              </label>
              {!x.builtin && <button className="round" aria-label={`Stop using ${x.repo}`} title="Stop using this source" onClick={() => void run(api.removeSource(x.repo), { text: `${x.repo} removed. Its pictures stay in your library.` })}><Icon name="bin" /></button>}
            </li>
          ))}
        </ul>
        <form onSubmit={(e) => void add(e)}>
          <label htmlFor="repo">Add a public repository</label>
          <div className="field">
            <input id="repo" type="text" value={repo} placeholder="github.com/owner/repo" spellCheck={false} aria-invalid={!!error} aria-describedby="repo-error" onChange={(e) => { setRepo(e.target.value); setError('') }} />
            <button className="primary" disabled={!repo.trim() || busy}>{busy ? 'Looking…' : 'Add'}</button>
          </div>
          <p id="repo-error" className="bad" role="alert">{error}</p>
        </form>
        </div>
      </section>

      <section>
        <div className="why">
          <h3>Checking</h3>
          <p>How often Rehang looks, and whether it keeps looking in the background.</p>
        </div>
        <div>
        <label className="row between">Look for new wallpapers
          <select value={s.intervalHours} onChange={(e) => void run(api.setSettings({ intervalHours: Number(e.target.value) }))}>
            {EVERY.map(([h, name]) => <option key={h} value={h}>{name}</option>)}
          </select>
        </label>
        <label className="row"><input type="checkbox" checked={s.runInTray} onChange={(e) => void run(api.setSettings({ runInTray: e.target.checked }))} />
          <span className="what"><span>Keep running when the window is closed</span><span className="sub">Stays in the tray so checks can continue.</span></span></label>
        <label className="row"><input type="checkbox" checked={s.startWithWindows} onChange={(e) => void run(api.setSettings({ startWithWindows: e.target.checked }))} />
          <span className="what"><span>Start with Windows</span><span className="sub">Opens quietly in the tray.</span></span></label>
        </div>
      </section>

      <section>
        <div className="why"><h3>Updates</h3></div>
        <div>
          <p>This is Rehang {state.version}. {state.update ? `Version ${state.update} is ready and goes in when you close the window.` : 'New versions install by themselves while the window is closed.'}</p>
          {state.update && <button className="link" onClick={() => void run(api.installUpdate())}>Restart to update now</button>}
        </div>
      </section>

      <section>
        <div className="why"><h3>About the pictures</h3></div>
        <div>
        <p>Every picture belongs to whoever made it, apart from the public-domain paintings and a few openly licensed photographs. Keep the rest to your own desktop.</p>
        <button className="link" onClick={credits}>See who made them</button>
        </div>
      </section>
    </div>
  )
}
