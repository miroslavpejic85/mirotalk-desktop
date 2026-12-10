// Add/edit a server instance or a quick link.

import { h, iconButton, field, toggle, select, confirmButton, toast } from '../dom.js';
import { pageHeader } from '../main.js';

export function serverView(app, params) {
    const existing = params.id ? app.instance(params.id) : null;
    const types = app.snapshot.catalog;
    const state = { kind: existing?.kind || 'sfu', removeKey: false };
    const type = () => app.type(state.kind);

    const nameInput = h('input', { type: 'text', maxlength: 40, value: existing?.name || '', placeholder: type().label });
    const urlInput = h('input', {
        type: 'url',
        autofocus: !existing,
        spellcheck: 'false',
        autocomplete: 'off',
        value: existing?.baseUrl || '',
        placeholder: 'https://meet.example.com',
    });
    const keyInput = h('input', {
        type: 'password',
        autocomplete: 'off',
        maxlength: 512,
        placeholder: existing?.hasApiKey ? 'Saved in keychain - type to replace' : 'Optional',
    });
    const typeInfo = h('div', { class: 'stack' });
    const keyBox = h('div', { class: 'stack' });
    const isDefault = existing && app.settings.defaultInstance === existing.id;
    state.makeDefault = Boolean(isDefault);
    const defaultBox = h('div');
    const docsBox = h('div');

    function renderType() {
        const t = type();
        nameInput.placeholder = t.label;
        typeInfo.replaceChildren(
            h('p', { class: 'hint', text: t.description }),
            t.demoUrl
                ? h(
                      'p',
                      { class: 'hint' },
                      'Self-hosting? Enter your server URL. To try it out, ',
                      h('a', { href: '#', text: `use the public demo`, onClick: (e) => (e.preventDefault(), (urlInput.value = t.demoUrl)) }),
                      '.',
                  )
                : '',
        );
        keyBox.replaceChildren();
        if (t.auth === 'apiKeyOptional') {
            keyBox.append(field('API key', keyInput, 'Kept in your OS keychain, never in the config file. Enables "who is online" for calling people.'));
            if (existing?.hasApiKey) {
                keyBox.append(toggle('Remove saved API key', state.removeKey, (v) => (state.removeKey = v)));
            }
        }
        defaultBox.replaceChildren(
            t.capabilities.includes('createMeeting') ? toggle('Default for new meetings', state.makeDefault, (v) => (state.makeDefault = v)) : h('span'),
        );
        docsBox.replaceChildren(
            t.docsUrl
                ? h('p', { class: 'hint' }, h('a', { href: '#', text: 'Documentation', onClick: (e) => (e.preventDefault(), app.run('open_link', { url: t.docsUrl })) }))
                : '',
        );
    }

    const kindSelect = select(
        types.map((t) => [t.kind, t.label]),
        state.kind,
        (kind) => {
            if (nameInput.value === type().label) nameInput.value = '';
            state.kind = kind;
            renderType();
        },
    );

    async function save() {
        const kind = state.kind;
        let apiKey = null;
        if (type().auth === 'apiKeyOptional') {
            if (keyInput.value.trim()) apiKey = keyInput.value.trim();
            else if (state.removeKey) apiKey = '';
        }
        const saved = await app.run('save_instance', {
            input: { id: existing?.id || null, name: nameInput.value.trim() || type().label, kind, baseUrl: urlInput.value, apiKey },
        });
        if (!saved) return;
        const wantDefault = state.makeDefault && type().capabilities.includes('createMeeting');
        const current = app.settings.defaultInstance;
        const next = wantDefault ? saved.id : current === saved.id ? null : current;
        if (next !== current) await app.run('save_settings', { settings: { ...app.settings, defaultInstance: next } });
        toast(existing ? 'Server updated' : 'Server added', 'ok');
        app.back();
        app.checkStatus(true);
    }

    async function remove() {
        if (await app.run('delete_instance', { id: existing.id })) {
            app.statuses.delete(existing.id);
            toast('Server removed', 'ok');
            app.back();
        }
    }

    urlInput.addEventListener('keydown', (e) => e.key === 'Enter' && save());
    renderType();

    return h(
        'div',
        { class: 'view' },
        pageHeader(
            existing ? 'Edit server' : 'Add server',
            existing && iconButton('up', 'Move up', () => app.run('move_item', { list: 'instances', id: existing.id, offset: -1 }, 'Moved up')),
            existing && iconButton('down', 'Move down', () => app.run('move_item', { list: 'instances', id: existing.id, offset: 1 }, 'Moved down')),
        ),
        h(
            'main',
            { class: 'content form' },
            field('Service type', kindSelect),
            typeInfo,
            field('Server URL', urlInput),
            field('Name', nameInput),
            keyBox,
            defaultBox,
            docsBox,
        ),
        h(
            'footer',
            { class: 'foot actions' },
            existing && confirmButton('Remove', 'Confirm remove', remove),
            h('button', { class: 'btn primary', type: 'button', text: existing ? 'Save' : 'Add server', onClick: save }),
        ),
    );
}

export function linkView(app, params) {
    const existing = params.id ? app.config.quickLinks.find((l) => l.id === params.id) : null;
    const state = { kind: existing?.kind || 'url' };
    const nameInput = h('input', { type: 'text', maxlength: 40, value: existing?.name || '', placeholder: 'e.g. Zoom', autofocus: !existing });
    const targetInput = h('input', { type: 'text', spellcheck: 'false', autocomplete: 'off', value: existing?.target || '' });
    const hint = h('span', { class: 'hint' });
    const targetLabel = h('span', { class: 'field-label' });
    const platform = app.snapshot.platform;

    function renderKind() {
        targetLabel.textContent = state.kind === 'url' ? 'Link' : 'Application';
        if (state.kind === 'url') {
            targetInput.placeholder = 'https://… or zoommtg:, msteams:, slack:…';
            hint.textContent = 'Web links open in your browser. App links (zoommtg:, msteams:, slack:, tg:, webex:…) open the installed app.';
        } else {
            targetInput.placeholder =
                platform === 'macos' ? '/Applications/zoom.us.app' : platform === 'windows' ? 'C:\\Program Files\\App\\app.exe' : '/usr/bin/app';
            hint.textContent = 'Full path to an installed application.';
        }
    }

    const kindSelect = select(
        [
            ['url', 'Web or app link'],
            ['app', 'Installed application'],
        ],
        state.kind,
        (kind) => {
            state.kind = kind;
            renderKind();
        },
    );

    async function save() {
        const ok = await app.run('save_quick_link', {
            input: { id: existing?.id || null, name: nameInput.value, kind: state.kind, target: targetInput.value },
        });
        if (ok) {
            toast(existing ? 'Link updated' : 'Link added', 'ok');
            app.back();
        }
    }

    async function remove() {
        if (await app.run('delete_quick_link', { id: existing.id })) {
            toast('Link removed', 'ok');
            app.back();
        }
    }

    targetInput.addEventListener('keydown', (e) => e.key === 'Enter' && save());
    renderKind();

    return h(
        'div',
        { class: 'view' },
        pageHeader(
            existing ? 'Edit link' : 'Add link',
            existing && iconButton('up', 'Move up', () => app.run('move_item', { list: 'links', id: existing.id, offset: -1 }, 'Moved up')),
            existing && iconButton('down', 'Move down', () => app.run('move_item', { list: 'links', id: existing.id, offset: 1 }, 'Moved down')),
        ),
        h(
            'main',
            { class: 'content form' },
            field('Name', nameInput),
            field('Type', kindSelect),
            h('label', { class: 'field' }, targetLabel, targetInput, hint),
        ),
        h(
            'footer',
            { class: 'foot actions' },
            existing && confirmButton('Remove', 'Confirm remove', remove),
            h('button', { class: 'btn primary', type: 'button', text: existing ? 'Save' : 'Add link', onClick: save }),
        ),
    );
}
