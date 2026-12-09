// App shell: state snapshot from Rust, a tiny view router and event wiring.

import { invoke, listen, errorText } from './tauri.js';
import { h, toast, iconButton } from './dom.js';
import { homeView } from './views/home.js';
import { createView, joinView, recentView } from './views/meeting.js';
import { serverView, linkView } from './views/edit.js';
import { settingsView } from './views/settings.js';
import { peopleView } from './views/people.js';

// `live` views are re-rendered when config/status changes; form views are not,
// so typing is never interrupted.
const VIEWS = {
    home: { render: homeView, live: true },
    create: { render: createView },
    join: { render: joinView },
    recent: { render: recentView, live: true },
    server: { render: serverView },
    link: { render: linkView },
    settings: { render: settingsView },
    people: { render: peopleView },
};

const STATUS_THROTTLE_MS = 30_000;

export const app = {
    snapshot: null,
    statuses: new Map(),
    view: 'home',
    params: {},
    lastCheck: 0,
    checking: false,

    get config() {
        return this.snapshot.config;
    },
    get settings() {
        return this.snapshot.config.settings;
    },
    type(kind) {
        return this.snapshot.catalog.find((t) => t.kind === kind);
    },
    can(instance, capability) {
        return this.type(instance.kind)?.capabilities.includes(capability);
    },
    instance(id) {
        return this.config.instances.find((i) => i.id === id);
    },
    meetingInstances() {
        return this.config.instances.filter((i) => this.can(i, 'createMeeting'));
    },
    defaultMeetingInstance() {
        const list = this.meetingInstances();
        return list.find((i) => i.id === this.settings.defaultInstance) || list[0];
    },

    async refresh() {
        this.snapshot = await invoke('get_state');
        for (const s of this.snapshot.statuses) this.statuses.set(s.id, s);
        applyTheme(this.settings.theme);
    },

    go(view, params = {}) {
        this.view = VIEWS[view] ? view : 'home';
        this.params = params;
        this.render();
    },

    back() {
        this.go('home');
    },

    render() {
        const root = document.getElementById('app');
        const scrollTop = root.querySelector('.content')?.scrollTop || 0;
        const sameView = root.dataset.view === this.view;
        root.dataset.view = this.view;
        root.replaceChildren(VIEWS[this.view].render(this, this.params));
        if (sameView) {
            const content = root.querySelector('.content');
            if (content) content.scrollTop = scrollTop;
        }
        root.querySelector('[autofocus]')?.focus();
    },

    /** Runs a command; shows its error as a toast. Returns undefined on failure. */
    async run(cmd, args, okMessage) {
        try {
            const result = await invoke(cmd, args);
            if (okMessage) toast(okMessage, 'ok');
            return result ?? true;
        } catch (err) {
            toast(errorText(err), 'error');
            return undefined;
        }
    },

    async checkStatus(force = false) {
        if (this.settings.statusChecks === 'off' && !force) return;
        if (this.checking || (!force && Date.now() - this.lastCheck < STATUS_THROTTLE_MS)) return;
        this.checking = true;
        this.lastCheck = Date.now();
        for (const inst of this.config.instances) {
            if (!this.statuses.has(inst.id)) this.statuses.set(inst.id, { id: inst.id, status: 'checking' });
        }
        if (VIEWS[this.view].live) this.render();
        try {
            await invoke('check_status', {});
        } catch (err) {
            toast(errorText(err), 'error');
        } finally {
            this.checking = false;
            if (VIEWS[this.view].live) this.render();
        }
    },
};

/** Page header used by every sub-view. */
export function pageHeader(title, ...actions) {
    return h(
        'header',
        { class: 'bar', 'data-tauri-drag-region': true },
        iconButton('back', 'Back', () => app.back()),
        h('h1', { class: 'bar-title', text: title, 'data-tauri-drag-region': true }),
        h('div', { class: 'bar-actions' }, actions),
    );
}

function applyTheme(theme) {
    if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme;
    else delete document.documentElement.dataset.theme;
}

async function boot() {
    try {
        await app.refresh();
    } catch (err) {
        document.getElementById('app').replaceChildren(
            h('div', { class: 'fatal' }, h('h1', { text: 'MiroTalk Desktop could not start' }), h('p', { text: errorText(err) })),
        );
        return;
    }
    app.render();

    listen('config-changed', async () => {
        await app.refresh();
        if (VIEWS[app.view].live) app.render();
    });
    listen('status', (reports) => {
        for (const r of reports) app.statuses.set(r.id, r);
        if (VIEWS[app.view].live) app.render();
    });
    listen('navigate', (view) => app.go(view));
    listen('popup-shown', () => app.checkStatus());

    document.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
            e.preventDefault();
            if (app.view === 'home') invoke('hide_window');
            else app.back();
        } else if ((e.metaKey || e.ctrlKey) && e.key === ',') {
            e.preventDefault();
            app.go('settings');
        }
    });
    // Block the webview's own context menu and file drops: this is an app, not a page.
    document.addEventListener('contextmenu', (e) => {
        if (!e.target.closest('input, textarea')) e.preventDefault();
    });
    window.addEventListener('online', () => app.render());
    window.addEventListener('offline', () => app.render());

    app.checkStatus();
}

boot();
