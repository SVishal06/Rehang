import { api } from './api'

/** Minimise, maximise and close, sized and spaced like the ones Windows draws. */
export const WindowButtons = (): React.JSX.Element => (
  <div className="winbar">
    <button aria-label="Minimise" tabIndex={-1} onClick={() => void api.window.minimize()}><svg width="10" height="10" aria-hidden="true"><path d="M0 5.5h10" /></svg></button>
    <button aria-label="Maximise" tabIndex={-1} onClick={() => void api.window.toggleMaximize()}><svg width="10" height="10" aria-hidden="true"><rect x=".5" y=".5" width="9" height="9" rx="1" /></svg></button>
    <button aria-label="Close" tabIndex={-1} className="shut" onClick={() => void api.window.close()}><svg width="10" height="10" aria-hidden="true"><path d="m.5.5 9 9M9.5.5l-9 9" /></svg></button>
  </div>
)
