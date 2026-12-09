// Settings: every change is saved immediately (no "Save" button to forget).

import { h, field, toggle, select, toast } from '../dom.js';
import { pageHeader } from '../main.js';

const REPO = 'https://github.com/miroslavpejic85/mirotalk-desktop';

/** Converts a keydown into a Tauri accelerator, e.g. "CommandOrControl+Shift+M". */
function accelerator(e, platform) {
    const mods = [];
    if (platform === 'macos') {
        if (e.metaKey) mods.push('CommandOrControl');
        if (e.ctrlKey) mods.push('Control');
    } else {
        if (e.ctrlKey) mods.push('CommandOrControl');
        if (e.metaKey) mods.push('Super');
    }
    if (e.altKey) mods.push('Alt');
    if (e.shiftKey) mods.push('Shift');
    const code = e.code;
    if (!code || /^(Shift|Control|Alt|Meta|OS)(Left|Right)?$/.test(code)) return null;
    const key = code.replace(/^Key/, '').replace(/^Digit/, '');
    const nonShift = mods.filter((m) => m !== 'Shift');
    // Function keys may stand alone; anything else needs a real modifier.
    if (nonShift.length === 0 && !/^F\d{1,2}$/.test(key)) return null;
    return [...mods, key].join('+');
}

function prettyShortcut(acc, platform) {
    if (!acc) return 'Disabled';
    const names = platform === 'macos' ? { CommandOrControl: '⌘', Control: '⌃', Alt: '⌥', Shift: '⇧' } : { CommandOrControl: 'Ctrl', Super: 'Win' };
    return acc
        .split('+')
        .map((p) => names[p] || p)
        .join(platform === 'macos' ? '' : '+');
}

function section(title, ...children) {
    return h('section', { class: 'section card' }, h('h2', { text: title }), ...children);
}

export function settingsView(app) {
    const s = app.settings;
    const platform = app.snapshot.platform;

    // Optimistic: update local settings first so quick successive changes
    // build on each other instead of on a stale snapshot.
    async function save(patch) {
        const next = { ...app.settings, ...patch };
        app.snapshot.config.settings = next;
        const ok = await app.run('save_settings', { settings: next });
        if (!ok) {
            await app.refresh();
            app.render();
        }
        return ok;
    }

    // Shortcut recorder
    const shortcutBtn = h('button', { class: 'btn shortcut', type: 'button', text: prettyShortcut(s.shortcut, platform) });
    let recording = false;
    function stopRecording(text) {
        recording = false;
        shortcutBtn.classList.remove('recording');
        shortcutBtn.textContent = text;
        document.removeEventListener('keydown', onKey, true);
    }
    async function onKey(e) {
        e.preventDefault();
        e.stopPropagation();
        if (e.key === 'Escape') return stopRecording(prettyShortcut(app.settings.shortcut, platform));
        const acc = accelerator(e, platform);
        if (!acc) return;
        stopRecording(prettyShortcut(acc, platform));
        if (await save({ shortcut: acc })) toast('Shortcut saved', 'ok');
    }
    shortcutBtn.addEventListener('click', () => {
        if (recording) return stopRecording(prettyShortcut(app.settings.shortcut, platform));
        recording = true;
        shortcutBtn.classList.add('recording');
        shortcutBtn.textContent = 'Press keys… (Esc to cancel)';
        document.addEventListener('keydown', onKey, true);
    });
    const clearShortcut = h('button', {
        class: 'btn ghost small',
        type: 'button',
        text: 'Disable',
        onClick: async () => (await save({ shortcut: '' })) && (shortcutBtn.textContent = 'Disabled'),
    });

    const nameInput = h('input', { type: 'text', maxlength: 32, value: s.displayName, placeholder: 'Your name in meetings' });
    nameInput.addEventListener('change', () => save({ displayName: nameInput.value.trim() }));

    const meetingServers = app.meetingInstances();
    const interval = h('input', { type: 'number', min: 1, max: 60, value: s.checkIntervalMin, class: 'narrow' });
    interval.addEventListener('change', () => save({ checkIntervalMin: Math.min(60, Math.max(1, Number(interval.value) || 5)) }));

    return h(
        'div',
        { class: 'view' },
        pageHeader('Settings'),
        h(
            'main',
            { class: 'content form' },
            section(
                'Appearance',
                field(
                    'Theme',
                    select(
                        [
                            ['system', 'System'],
                            ['light', 'Light'],
                            ['dark', 'Dark'],
                        ],
                        s.theme,
                        (theme) => save({ theme }),
                    ),
                ),
            ),
            section(
                'Meetings',
                field('Display name', nameInput, 'Pre-fills your name when you start or join a meeting.'),
                meetingServers.length > 0 &&
                    field(
                        'Default server',
                        select(
                            meetingServers.map((i) => [i.id, i.name]),
                            app.defaultMeetingInstance()?.id,
                            (id) => save({ defaultInstance: id }),
                        ),
                        'Used by "Start instant meeting" in the tray menu.',
                    ),
                toggle('Microphone on when joining', s.defaultAudio, (v) => save({ defaultAudio: v })),
                toggle('Camera on when joining', s.defaultVideo, (v) => save({ defaultVideo: v })),
            ),
            section(
                'Desktop',
                toggle('Launch at login', s.autostart, (v) => save({ autostart: v }), 'Starts quietly in the tray.'),
                toggle('Hide when clicking outside', s.hideOnBlur, (v) => save({ hideOnBlur: v })),
                toggle('Notifications', s.notifications, (v) => save({ notifications: v })),
                h(
                    'div',
                    { class: 'field' },
                    h('span', { class: 'field-label', text: 'Global shortcut (show / hide)' }),
                    h('div', { class: 'input-group' }, shortcutBtn, clearShortcut),
                    app.snapshot.shortcutError && h('span', { class: 'error', text: app.snapshot.shortcutError }),
                ),
            ),
            section(
                'Server status',
                field(
                    'Check status',
                    select(
                        [
                            ['off', 'Never'],
                            ['onOpen', 'When the popup opens'],
                            ['background', 'In the background'],
                        ],
                        s.statusChecks,
                        async (statusChecks) => {
                            if (await save({ statusChecks })) app.render();
                        },
                    ),
                    'Background checks notify you when a server goes offline or comes back.',
                ),
                s.statusChecks === 'background' && field('Every (minutes)', interval),
            ),
            section(
                'Privacy',
                h('p', {
                    class: 'hint',
                    text: 'MiroTalk Desktop collects no telemetry and needs no account. It only contacts the servers you add, and only for the status checks chosen above. API keys are stored in your OS keychain.',
                }),
            ),
            section(
                'About',
                h('p', { class: 'hint', text: `MiroTalk Desktop ${app.snapshot.version} - Simple. Click. Meet.` }),
                h(
                    'div',
                    { class: 'link-row' },
                    h('a', { href: '#', text: 'GitHub', onClick: (e) => (e.preventDefault(), app.run('open_link', { url: REPO })) }),
                    h('a', { href: '#', text: 'Documentation', onClick: (e) => (e.preventDefault(), app.run('open_link', { url: 'https://docs.mirotalk.com/mirotalk-desktop/' })) }),
                    h('a', { href: '#', text: 'Report an issue', onClick: (e) => (e.preventDefault(), app.run('open_link', { url: `${REPO}/issues` })) }),
                ),
            ),
        ),
    );
}
