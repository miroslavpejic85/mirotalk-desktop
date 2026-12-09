// Home: header, quick actions, services, quick links, quit.

import { h, icon, iconButton, serviceBadge, letterBadge } from '../dom.js';
import { invoke } from '../tauri.js';

const STATUS_TEXT = { online: 'Online', offline: 'Offline', unknown: 'Unknown', checking: 'Checking…' };

function overallStatus(app) {
    if (!navigator.onLine) return { cls: 'offline', text: 'No network' };
    if (app.checking) return { cls: 'checking', text: 'Checking servers…' };
    const list = app.config.instances.map((i) => app.statuses.get(i.id)?.status).filter((s) => s && s !== 'unknown');
    if (list.length === 0) return { cls: 'online', text: 'Ready' };
    const online = list.filter((s) => s === 'online').length;
    if (online === list.length) return { cls: 'online', text: 'Online' };
    if (online === 0) return { cls: 'offline', text: 'Servers unreachable' };
    return { cls: 'partial', text: `${online} of ${list.length} servers online` };
}

function header(app) {
    const status = overallStatus(app);
    return h(
        'header',
        { class: 'bar home-bar', 'data-tauri-drag-region': true },
        h('img', { class: 'logo', src: 'assets/logo.svg', alt: '', 'data-tauri-drag-region': true }),
        h(
            'div',
            { class: 'brand', 'data-tauri-drag-region': true },
            h('span', { class: 'brand-name', text: 'MiroTalk Desktop', 'data-tauri-drag-region': true }),
            h('span', { class: `presence ${status.cls}`, 'data-tauri-drag-region': true }, h('i', { class: 'dot' }), status.text),
        ),
        h(
            'div',
            { class: 'bar-actions' },
            iconButton('settings', 'Settings', () => app.go('settings')),
            iconButton('x', 'Hide to tray (Esc)', () => invoke('hide_window')),
        ),
    );
}

function quickActions(app) {
    const tile = (iconName, label, onClick, primary) =>
        h('button', { class: `tile${primary ? ' primary' : ''}`, type: 'button', onClick }, icon(iconName, 'tile-icon'), h('span', { text: label }));
    return h(
        'div',
        { class: 'tiles' },
        tile('video', 'Create Meeting', () => app.go('create'), true),
        tile('join', 'Join Meeting', () => app.go('join')),
        tile('clock', 'Recent', () => app.go('recent')),
    );
}

function statusPill(app, inst) {
    const report = app.statuses.get(inst.id);
    if (!report) return null;
    let title = STATUS_TEXT[report.status];
    if (report.detail) title += ` - ${report.detail}`;
    if (report.latencyMs != null) title += ` (${report.latencyMs} ms)`;
    return h('span', { class: `presence ${report.status}`, title }, h('i', { class: 'dot' }), STATUS_TEXT[report.status]);
}

function serviceRow(app, inst) {
    const type = app.type(inst.kind);
    const isDefault = app.meetingInstances().length > 1 && app.defaultMeetingInstance()?.id === inst.id;
    return h(
        'li',
        { class: 'row' },
        h(
            'button',
            { class: 'row-main', type: 'button', title: `${type.label} - ${inst.baseUrl}\nClick to edit`, onClick: () => app.go('server', { id: inst.id }) },
            serviceBadge(inst.kind, type.color),
            h('span', { class: 'row-text' }, h('span', { class: 'row-title', text: inst.name }), isDefault && h('span', { class: 'tag', text: 'default' })),
        ),
        statusPill(app, inst),
        app.can(inst, 'presence') && inst.hasApiKey && iconButton('users', 'Who is online', () => app.go('people', { id: inst.id }), 'icon-btn small'),
        h('button', { class: 'btn small outline', type: 'button', text: 'Open', onClick: () => app.run('open_instance', { id: inst.id }) }),
    );
}

function addRow(label, onClick) {
    return h(
        'li',
        { class: 'row' },
        h('button', { class: 'row-main add', type: 'button', onClick }, icon('plus', 'badge ghost'), h('span', { class: 'row-title', text: label })),
    );
}

function services(app) {
    const list = app.config.instances;
    return h(
        'section',
        { class: 'section' },
        h(
            'div',
            { class: 'section-head' },
            h('h2', { text: 'MiroTalk Services' }),
            list.length > 0 && iconButton('refresh', 'Check server status', () => app.checkStatus(true), 'icon-btn small'),
        ),
        h('ul', { class: 'list' }, list.map((inst) => serviceRow(app, inst)), addRow('Add server…', () => app.go('server'))),
    );
}

function quickLinks(app) {
    return h(
        'section',
        { class: 'section' },
        h('div', { class: 'section-head' }, h('h2', { text: 'Quick Links' })),
        h(
            'ul',
            { class: 'list' },
            app.config.quickLinks.map((link) =>
                h(
                    'li',
                    { class: 'row' },
                    h(
                        'button',
                        { class: 'row-main', type: 'button', title: link.target, onClick: () => app.run('open_quick_link', { id: link.id }) },
                        letterBadge(link.name),
                        h('span', { class: 'row-title', text: link.name }),
                    ),
                    iconButton('pencil', `Edit ${link.name}`, () => app.go('link', { id: link.id }), 'icon-btn small reveal'),
                    icon(link.kind === 'app' ? 'app' : 'external', 'icon muted'),
                ),
            ),
            addRow('Add link…', () => app.go('link')),
        ),
    );
}

export function homeView(app) {
    return h(
        'div',
        { class: 'view' },
        header(app),
        h('main', { class: 'content' }, quickActions(app), services(app), quickLinks(app)),
        h(
            'footer',
            { class: 'foot' },
            h('button', { class: 'row-main quit', type: 'button', onClick: () => invoke('quit_app') }, icon('power'), h('span', { text: 'Quit' })),
        ),
    );
}
