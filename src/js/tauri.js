// Thin bridge to the Rust core. `window.__TAURI__` is provided by Tauri
// (`withGlobalTauri`); no npm runtime dependency is needed.

const tauri = window.__TAURI__;

export function invoke(cmd, args) {
    return tauri.core.invoke(cmd, args);
}

export function listen(event, handler) {
    return tauri.event.listen(event, (e) => handler(e.payload));
}

/** Rust commands reject with a plain message string. */
export function errorText(err) {
    if (typeof err === 'string') return err;
    return err?.message || 'Something went wrong';
}
