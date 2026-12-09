// Minimal DOM helpers. User data is only ever set through textContent /
// attributes, never through innerHTML.

import { svg, SERVICE_GLYPH } from './icons.js';

/**
 * h('button', { class: 'btn', onClick: fn, title: 'x' }, 'Label', childNode)
 * Props: `class`, `text`, `on<Event>`, `dataset`, boolean/string attributes.
 */
export function h(tag, props = {}, ...children) {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props || {})) {
        if (value === undefined || value === null || value === false) continue;
        if (key === 'class') el.className = value;
        else if (key === 'text') el.textContent = value;
        else if (key === 'dataset') Object.assign(el.dataset, value);
        else if (key.startsWith('on') && typeof value === 'function') el.addEventListener(key.slice(2).toLowerCase(), value);
        else if (key === 'value') el.value = value;
        else if (key === 'checked') el.checked = Boolean(value);
        else el.setAttribute(key, value === true ? '' : String(value));
    }
    append(el, children);
    return el;
}

function append(el, children) {
    for (const child of children.flat()) {
        if (child === null || child === undefined || child === false) continue;
        el.append(child instanceof Node ? child : document.createTextNode(String(child)));
    }
}

export function icon(name, cls = 'icon') {
    const span = document.createElement('span');
    span.className = cls;
    span.innerHTML = svg(name); // constant markup from icons.js only
    return span;
}

export function iconButton(name, title, onClick, cls = 'icon-btn') {
    return h('button', { class: cls, type: 'button', title, 'aria-label': title, onClick }, icon(name));
}

export function serviceBadge(kind, color) {
    const badge = icon(SERVICE_GLYPH[kind] || 'server', 'badge');
    badge.style.setProperty('--badge', color || '#64748b');
    return badge;
}

/** Colored letter avatar for quick links (no favicon fetching = no tracking). */
export function letterBadge(name) {
    const letter = (name.trim()[0] || '?').toUpperCase();
    let hash = 0;
    for (const ch of name) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
    const badge = h('span', { class: 'badge letter', text: letter });
    badge.style.setProperty('--badge', `hsl(${hash % 360} 62% 48%)`);
    return badge;
}

export function field(label, control, hint) {
    return h('label', { class: 'field' }, h('span', { class: 'field-label', text: label }), control, hint && h('span', { class: 'hint', text: hint }));
}

export function toggle(label, checked, onChange, hint) {
    const input = h('input', { type: 'checkbox', role: 'switch', checked, onChange: () => onChange(input.checked) });
    return h(
        'label',
        { class: 'toggle' },
        h('span', { class: 'toggle-text' }, h('span', { text: label }), hint && h('span', { class: 'hint', text: hint })),
        input,
    );
}

export function select(options, value, onChange) {
    const el = h(
        'select',
        { onChange: () => onChange?.(el.value) },
        options.map(([v, label]) => h('option', { value: v, text: label })),
    );
    el.value = value ?? '';
    return el;
}

/** A button that asks for a second click before running a destructive action. */
export function confirmButton(label, confirmLabel, onConfirm, cls = 'btn danger') {
    let armed = false;
    let timer;
    const btn = h('button', {
        class: cls,
        type: 'button',
        text: label,
        onClick: () => {
            if (armed) {
                clearTimeout(timer);
                onConfirm();
                return;
            }
            armed = true;
            btn.textContent = confirmLabel;
            btn.classList.add('armed');
            timer = setTimeout(() => {
                armed = false;
                btn.textContent = label;
                btn.classList.remove('armed');
            }, 3000);
        },
    });
    return btn;
}

let toastTimer;
export function toast(message, kind = 'info') {
    const el = document.getElementById('toast');
    el.textContent = message;
    el.className = `toast show ${kind}`;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (el.className = 'toast'), kind === 'error' ? 4500 : 2200);
}

export function timeAgo(ms) {
    const s = Math.max(0, Math.round((Date.now() - ms) / 1000));
    if (s < 60) return 'just now';
    const m = Math.round(s / 60);
    if (m < 60) return `${m} min ago`;
    const hrs = Math.round(m / 60);
    if (hrs < 24) return `${hrs} h ago`;
    const d = Math.round(hrs / 24);
    if (d < 7) return `${d} d ago`;
    return new Date(ms).toLocaleDateString();
}
