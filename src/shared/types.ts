// Mirrors src-tauri/src/model.rs.
export type CollectionId = 'out' | 'light' | 'sky' | 'holding' | 'still' | 'words'
/** What the source says about reuse. 'unknown' means no licence was found, so the rights are the artist's. */
export type License = 'public-domain' | 'cc0' | 'cc-by' | 'cc-by-sa' | 'pexels' | 'unknown'
export type Fit = 'fill' | 'fit' | 'stretch' | 'center'

export interface Item {
  /** Git blob SHA-1 of the original file. Identical pictures share an id across repos. */
  id: string
  title: string
  artist: string
  note: string
  /** null for pictures the sync found by itself: nobody has sorted them yet. */
  collection: CollectionId | null
  repo: string
  sourceUrl: string
  file: string
  width: number
  height: number
  /** Average colour in OKLCH, shown while the picture loads. */
  hue: number
  chroma: number
  addedAt: number
  arrival: boolean
  license: License
  /** The photographer's own page, where one is documented. */
  originalUrl: string
}

export interface Source {
  repo: string
  /** Only files under this folder are considered. Empty means the whole repo. */
  prefix: string
  enabled: boolean
  builtin: boolean
  lastError?: string
}

export interface Settings {
  intervalHours: number
  runInTray: boolean
  startWithWindows: boolean
  fit: Fit
}

export interface SyncState {
  phase: 'idle' | 'checking' | 'downloading'
  done: number
  total: number
  lastChecked: number | null
  error: string | null
}

export interface State {
  items: Item[]
  currentId: string | null
  canUndo: boolean
  settings: Settings
  sources: Source[]
  sync: SyncState
  screen: { width: number; height: number }
  version: string
  /** A newer version that is ready to install. */
  update: string | null
}

export type Result = { ok: true } | { ok: false; error: string }

export interface Api {
  image(kind: 'thumb' | 'full', id: string): string
  window: { minimize(): Promise<void>; toggleMaximize(): Promise<void>; close(): Promise<void> }
  getState(): Promise<State>
  onState(cb: (s: State) => void): () => void
  onOpen(cb: (id: string) => void): () => void
  apply(id: string, fit: Fit): Promise<Result>
  undo(): Promise<Result>
  keep(id: string, collection: CollectionId): Promise<Result>
  remove(id: string): Promise<Result>
  restore(id: string): Promise<Result>
  checkNow(): Promise<Result>
  /** Restarts into the newer version. */
  installUpdate(): Promise<Result>
  setSettings(patch: Partial<Settings>): Promise<Result>
  addSource(input: string): Promise<Result>
  setSourceEnabled(repo: string, enabled: boolean): Promise<Result>
  removeSource(repo: string): Promise<Result>
  openSource(id: string, original?: boolean): Promise<void>
  openRepo(repo: string): Promise<void>
  setFullscreen(on: boolean): Promise<void>
  onFullscreen(cb: (on: boolean) => void): () => void
}
