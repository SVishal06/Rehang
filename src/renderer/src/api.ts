import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { Api } from '../../shared/types'

/** `listen` resolves later; this lets callers unsubscribe straight away, as effects need. */
const on = <T>(name: string, cb: (v: T) => void): (() => void) => {
  const off = listen<T>(name, (e) => cb(e.payload))
  return () => void off.then((f) => f())
}

export const api: Api = {
  image: (kind, id) => `http://wall.localhost/${kind}/${id}`,
  window: {
    minimize: () => getCurrentWindow().minimize(),
    toggleMaximize: () => getCurrentWindow().toggleMaximize(),
    close: () => getCurrentWindow().close()
  },
  getState: () => invoke('get_state'),
  onState: (cb) => on('state', cb),
  onOpen: (cb) => {
    void invoke<boolean>('take_open_request').then((yes) => { if (yes) cb('arrivals') })
    return on('open', cb)
  },
  apply: (id, fit) => invoke('apply', { id, fit }),
  undo: () => invoke('undo'),
  keep: (id, collection) => invoke('keep', { id, collection }),
  remove: (id) => invoke('remove', { id }),
  restore: (id) => invoke('restore', { id }),
  checkNow: () => invoke('check_now'),
  installUpdate: () => invoke('install_update'),
  setSettings: (patch) => invoke('set_settings', { patch }),
  addSource: (input) => invoke('add_source', { input }),
  setSourceEnabled: (repo, enabled) => invoke('set_source_enabled', { repo, enabled }),
  removeSource: (repo) => invoke('remove_source', { repo }),
  openSource: (id, original = false) => invoke('open_source', { id, original }),
  openRepo: (repo) => invoke('open_repo', { repo }),
  setFullscreen: (on) => invoke('set_fullscreen', { on }),
  onFullscreen: (cb) => on('fullscreen', cb)
}
