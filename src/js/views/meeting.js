// Create / Join / Recent meeting views.

import { h, icon, iconButton, serviceBadge, field, toggle, select, confirmButton, timeAgo, toast } from '../dom.js';
import { invoke, errorText } from '../tauri.js';
import { pageHeader } from '../main.js';

function serviceOptions(app, instances) {
    return instances.map((i) => [i.id, `${i.name} (${app.type(i.kind).short})`]);
}

function noServers(app) {
    return h(
        'div',
        { class: 'empty' },
        h('p', { text: 'Add a MiroTalk server that can host meetings first.' }),
        h('button', { class: 'btn primary', type: 'button', text: 'Add server', onClick: () => app.go('server') }),
    );
}

function nameHint(app) {
    const name = app.settings.displayName;
    return h(
        'p',
        { class: 'hint inline' },
        name ? `Joining as ${name}. ` : 'No display name set - the meeting will ask for it. ',
        h('a', { href: '#', text: 'Change', onClick: (e) => (e.preventDefault(), app.go('settings')) }),
    );
}

function mediaToggles(state) {
    return h(
        'div',
        { class: 'media' },
        toggle('Microphone on', state.audio, (v) => (state.audio = v)),
        toggle('Camera on', state.video, (v) => (state.video = v)),
    );
}

export function createView(app, params) {
    const instances = app.meetingInstances();
    if (instances.length === 0) return h('div', { class: 'view' }, pageHeader('Create meeting'), h('main', { class: 'content' }, noServers(app)));

    const state = {
        instanceId: (params.id && app.instance(params.id)?.id) || app.defaultMeetingInstance().id,
        room: '',
        links: null,
        audio: app.settings.defaultAudio,
        video: app.settings.defaultVideo,
    };

    const roomInput = h('input', { type: 'text', spellcheck: 'false', autocomplete: 'off', maxlength: 64, 'aria-label': 'Room name' });
    const inviteText = h('output', { class: 'invite-url' });
    const error = h('p', { class: 'error', role: 'alert' });
    const startBtn = h('button', { class: 'btn primary block', type: 'button', disabled: true, onClick: start });
    const copyBtn = h('button', { class: 'btn small', type: 'button', disabled: true, onClick: copyInvite }, icon('copy'), 'Copy link');
    const emailBtn = h('button', { class: 'btn small', type: 'button', disabled: true, onClick: emailInvite }, icon('mail'), 'Email');
    const qrBtn = h('button', { class: 'btn small', type: 'button', disabled: true, 'aria-expanded': 'false', 'aria-controls': 'invite-qr', text: 'Show QR code', onClick: toggleQr });
    const qrImg = h('img', { alt: 'QR code for the meeting invite link', hidden: true });
    const qrError = h('p', { class: 'error', role: 'alert' });
    const qrPanel = h('div', { id: 'invite-qr', class: 'invite-qr', hidden: true }, qrImg, qrError, h('p', { class: 'hint', text: 'Scan with your phone camera to join.' }));
    const inviteBox = h(
        'div',
        { class: 'invite' },
        h('span', { class: 'field-label', text: 'Invite link' }),
        inviteText,
        h('div', { class: 'invite-actions' }, copyBtn, emailBtn, qrBtn),
        qrPanel,
    );
    const mediaBox = h('div');
    const instance = () => app.instance(state.instanceId);

    function renderService() {
        const inst = instance();
        startBtn.replaceChildren(icon('video'), inst.kind === 'bro' ? 'Start broadcast' : 'Start meeting');
        mediaBox.replaceChildren(app.can(inst, 'mediaOptions') ? mediaToggles(state) : h('span'));
    }

    let seq = 0;
    let qrSeq = 0;
    let qrUrl = null;
    let qrVisible = false;
    let debounce;

    function setLinkActions(enabled) {
        startBtn.disabled = copyBtn.disabled = emailBtn.disabled = qrBtn.disabled = !enabled;
    }

    // Keeps the previous link and QR on screen (faded) until the new one
    // arrives, so typing a room name does not make the panel jump.
    function markStale() {
        ++seq;
        ++qrSeq;
        state.links = null;
        inviteBox.classList.add('stale');
        inviteBox.setAttribute('aria-busy', 'true');
        setLinkActions(false);
    }

    function clearQr() {
        ++qrSeq;
        qrUrl = null;
        qrImg.hidden = true;
        qrImg.removeAttribute('src');
    }

    async function renderQr() {
        const url = state.links?.inviteUrl;
        if (!qrVisible || !url || url === qrUrl) return;
        const mine = ++qrSeq;
        try {
            const svg = await invoke('invite_qr', { url });
            if (mine !== qrSeq) return;
            qrImg.src = `data:image/svg+xml,${encodeURIComponent(svg)}`;
            qrImg.hidden = false;
            qrUrl = url;
            qrError.textContent = '';
        } catch (err) {
            if (mine !== qrSeq) return;
            clearQr();
            qrError.textContent = errorText(err);
        }
    }

    function toggleQr() {
        qrVisible = !qrVisible;
        qrPanel.hidden = !qrVisible;
        qrBtn.textContent = qrVisible ? 'Hide QR code' : 'Show QR code';
        qrBtn.setAttribute('aria-expanded', String(qrVisible));
        if (qrVisible && qrUrl !== state.links?.inviteUrl) clearQr();
        renderQr();
    }

    async function refreshLinks(room) {
        markStale();
        const mine = seq;
        try {
            const links = await invoke('meeting_links', { instanceId: state.instanceId, room: room || null });
            if (mine !== seq) return;
            state.links = links;
            state.room = links.room;
            if (!room) roomInput.value = links.room;
            inviteText.textContent = links.inviteUrl;
            error.textContent = '';
            setLinkActions(true);
            renderQr();
        } catch (err) {
            if (mine !== seq) return;
            inviteText.textContent = '';
            error.textContent = errorText(err);
            clearQr();
        } finally {
            if (mine === seq) {
                inviteBox.classList.remove('stale');
                inviteBox.removeAttribute('aria-busy');
            }
        }
    }

    roomInput.addEventListener('input', () => {
        clearTimeout(debounce);
        markStale();
        debounce = setTimeout(() => refreshLinks(roomInput.value.trim()), 200);
    });

    const serviceSelect = select(serviceOptions(app, instances), state.instanceId, (id) => {
        clearTimeout(debounce);
        state.instanceId = id;
        renderService();
        refreshLinks(roomInput.value.trim());
    });

    async function copyInvite() {
        if (state.links) await app.run('copy_text', { text: state.links.inviteUrl }, 'Invite link copied');
    }

    async function emailInvite() {
        if (state.links) await app.run('share_email', { url: state.links.inviteUrl, service: instance().name });
    }

    async function start() {
        if (!state.links) return;
        startBtn.disabled = true;
        const ok = await app.run('start_meeting', { instanceId: state.instanceId, room: state.room, audio: state.audio, video: state.video });
        startBtn.disabled = !state.links;
        if (ok) {
            toast('Meeting opened in your browser', 'ok');
            app.back();
        }
    }

    renderService();
    refreshLinks(null);

    return h(
        'div',
        { class: 'view' },
        pageHeader('Create meeting'),
        h(
            'main',
            { class: 'content form' },
            field('Service', serviceSelect),
            field(
                'Room',
                h('div', { class: 'input-group' }, roomInput, iconButton('refresh', 'New random room', () => {
                    clearTimeout(debounce);
                    roomInput.value = '';
                    refreshLinks(null);
                })),
            ),
            error,
            mediaBox,
            inviteBox,
            nameHint(app),
        ),
        h('footer', { class: 'foot actions' }, startBtn),
    );
}

/** Which configured server a pasted link belongs to (display only; Rust re-checks). */
function matchServer(app, text) {
    let url;
    try {
        url = new URL(text.includes('://') ? text : `https://${text}`);
    } catch {
        return null;
    }
    return app.config.instances.find((i) => {
        const base = new URL(i.baseUrl);
        const prefix = base.pathname.replace(/\/$/, '');
        return base.origin === url.origin && (!prefix || url.pathname === prefix || url.pathname.startsWith(`${prefix}/`));
    });
}

export function joinView(app) {
    const instances = app.meetingInstances();
    const state = {
        instanceId: app.defaultMeetingInstance()?.id || '',
        audio: app.settings.defaultAudio,
        video: app.settings.defaultVideo,
    };
    const input = h('input', {
        type: 'text',
        autofocus: true,
        spellcheck: 'false',
        autocomplete: 'off',
        placeholder: 'Paste a meeting link or type a room',
        'aria-label': 'Meeting link or room',
    });
    const details = h('div', { class: 'stack' });
    const joinBtn = h('button', { class: 'btn primary block', type: 'button', onClick: join }, icon('join'), 'Join meeting');

    const isLink = (text) => text.includes('://') || text.includes('/');

    function renderDetails() {
        const text = input.value.trim();
        if (!text) {
            details.replaceChildren(h('p', { class: 'hint', text: 'Links open exactly as shared, including passwords or encryption keys they contain.' }));
            return;
        }
        if (isLink(text)) {
            const server = matchServer(app, text);
            details.replaceChildren(
                h(
                    'p',
                    { class: 'hint' },
                    server ? `Opens on ${server.name}.` : 'This link is not on one of your servers - it will open in your browser.',
                ),
            );
            return;
        }
        if (instances.length === 0) {
            details.replaceChildren(noServers(app));
            return;
        }
        const inst = app.instance(state.instanceId);
        details.replaceChildren(
            field(
                'Service',
                select(serviceOptions(app, instances), state.instanceId, (id) => {
                    state.instanceId = id;
                    renderDetails();
                }),
            ),
            inst && app.can(inst, 'mediaOptions') ? mediaToggles(state) : null,
            nameHint(app),
        );
    }

    async function join() {
        const text = input.value.trim();
        if (!text) {
            input.focus();
            return;
        }
        joinBtn.disabled = true;
        const ok = await app.run('join_meeting', {
            input: text,
            instanceId: isLink(text) ? null : state.instanceId || null,
            audio: state.audio,
            video: state.video,
        });
        joinBtn.disabled = false;
        if (ok) {
            toast('Meeting opened in your browser', 'ok');
            app.back();
        }
    }

    // Re-render when the mode changes (empty/link/room) so a focused select is
    // not rebuilt on every keystroke; links re-render to update the server match.
    const mode = () => {
        const text = input.value.trim();
        return !text ? 'empty' : isLink(text) ? 'link' : 'room';
    };
    let lastMode = 'empty';
    input.addEventListener('input', () => {
        const now = mode();
        if (now !== lastMode || now === 'link') renderDetails();
        lastMode = now;
    });
    input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') join();
    });
    renderDetails();

    return h(
        'div',
        { class: 'view' },
        pageHeader('Join meeting'),
        h('main', { class: 'content form' }, field('Meeting link or room', input), details),
        h('footer', { class: 'foot actions' }, joinBtn),
    );
}

export function recentView(app) {
    const recent = app.config.recent;
    const row = (r) => {
        const inst = r.instanceId && app.instance(r.instanceId);
        const type = r.kind && app.type(r.kind);
        const room = r.room && r.room.length > 24 ? `${r.room.slice(0, 8)}…${r.room.slice(-4)}` : r.room;
        return h(
            'li',
            { class: 'row' },
            h(
                'button',
                { class: 'row-main', type: 'button', title: `Rejoin\n${r.url}`, onClick: () => rejoin(r.id) },
                type ? serviceBadge(r.kind, type.color) : icon('globe', 'badge ghost'),
                h(
                    'span',
                    { class: 'row-text two-line' },
                    h('span', { class: 'row-title', text: inst ? inst.name : r.label }),
                    h('span', { class: 'row-sub', text: [room, timeAgo(r.at)].filter(Boolean).join(' · ') }),
                ),
            ),
            iconButton('copy', 'Copy invite link', () => app.run('copy_text', { text: r.url }, 'Invite link copied'), 'icon-btn small'),
            iconButton('x', 'Remove from recent', () => app.run('remove_recent', { id: r.id }), 'icon-btn small'),
        );
    };

    async function rejoin(id) {
        if (await app.run('rejoin_recent', { id })) toast('Meeting opened in your browser', 'ok');
    }

    return h(
        'div',
        { class: 'view' },
        pageHeader('Recent meetings'),
        h(
            'main',
            { class: 'content' },
            recent.length
                ? h('ul', { class: 'list' }, recent.map(row))
                : h('div', { class: 'empty' }, icon('clock', 'empty-icon'), h('p', { text: 'Meetings you create or join appear here.' })),
        ),
        recent.length > 0 && h('footer', { class: 'foot actions' }, confirmButton('Clear history', 'Click again to clear', () => app.run('remove_recent', { id: null }), 'btn ghost')),
    );
}
