// Call-me presence: people online on a Call-me server, one click to call.
// Uses the server's own API (GET /api/v1/connected) - nothing is simulated.

import { h, icon, iconButton, toast } from '../dom.js';
import { invoke, errorText } from '../tauri.js';
import { pageHeader } from '../main.js';

export function peopleView(app, params) {
    const inst = app.instance(params.id);
    if (!inst) {
        queueMicrotask(() => app.back());
        return h('div');
    }
    const body = h('main', { class: 'content' }, h('p', { class: 'hint center', text: 'Loading…' }));

    async function load() {
        try {
            const users = await invoke('callme_online', { instanceId: inst.id });
            body.replaceChildren(
                users.length
                    ? h(
                          'ul',
                          { class: 'list' },
                          users.map((u) =>
                              h(
                                  'li',
                                  { class: 'row' },
                                  h('span', { class: 'row-main static' }, h('span', { class: 'avatar', text: u.user[0].toUpperCase() }), h('span', { class: 'row-title', text: u.user })),
                                  h('span', { class: 'presence online' }, h('i', { class: 'dot' }), 'Online'),
                                  h('button', { class: 'btn small primary', type: 'button', onClick: () => call(u) }, icon('phone'), 'Call'),
                              ),
                          ),
                      )
                    : h('div', { class: 'empty' }, icon('users', 'empty-icon'), h('p', { text: 'Nobody else is online right now.' })),
                h('p', { class: 'hint center', text: `Calls open in your browser as "${app.settings.displayName}".` }),
            );
        } catch (err) {
            body.replaceChildren(h('div', { class: 'empty' }, h('p', { class: 'error', text: errorText(err) })));
        }
    }

    async function call(user) {
        if (await app.run('callme_call', { instanceId: inst.id, url: user.callUrl })) toast(`Calling ${user.user}…`, 'ok');
    }

    load();
    return h('div', { class: 'view' }, pageHeader(`Online on ${inst.name}`, iconButton('refresh', 'Refresh', load)), body);
}
