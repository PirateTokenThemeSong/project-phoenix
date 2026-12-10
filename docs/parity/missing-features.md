# Missing features: what the real client has that Phoenix lacks entirely

The other parity tables list what someone thought of checking. This one starts from the other end: everything the 2026 client can show a user, pulled from its own bundle, then diffed against Phoenix by hand in the demo.

## Method

Sources, all read-only:

| source | what was extracted | size |
|---|---|---|
| `current-client/js/web.*.js`, settings search module | settings nodes (panels, categories, items) | 503 nodes, 32 panels, 85 categories |
| all chunks, `MenuItem` / `MenuCheckboxItem` / `MenuRadioItem` ids | context and overflow menu items, resolved to English labels | 571 items in 97 `navId` menus |
| route table in `web.*.js` | app routes | 138 |
| keybind table in `web.*.js` | keyboard combos | 69 |
| English and French message bundles | user-facing strings | 22,249 EN, 22,406 FR |
| strings of the main bundle with no Phoenix key and no Phoenix literal | candidate gaps | 2,067 (mostly country names, game genres, billing, staff tools, experiments) |

Each candidate that a normal user could plausibly reach was then tried in the demo through the automation MCP tools. Staff tools, experiments, store SKUs, Windows-only features and Nitro purchase flows were dropped from the list.

Ranking is by how often a normal user would hit the feature: things done several times per session first, things seen once a month last.

Legend: ✅ added and checked, ❌ still missing.

## Features

| # | feature | where in the real client | status | how it was checked / why it is left |
|---|---|---|---|---|
| 1 | Text formatting bar on selection (Bold, Italic, Underline, Strikethrough, Quote, Code, Spoiler) | composer, after selecting text with the mouse | ✅ | `format_bar.rs`, toggles wrap and unwrap; unit tests for wrap, unwrap, quote prefix, spoiler and code; demo: drag-select in the composer shows the bar, Bold wraps in `**` and a second click unwraps |
| 2 | Emoticons typed as text (`:)`, `<3`) converted to emoji on send | composer send and message edit | ✅ | the setting was on by default but the conversion sat in a dead code path; now applied in send, scheduled send and edit; demo: `:)` arrives as 🙂 |
| 3 | Remove all embeds (X on an embed, confirm modal, Shift skips it) | hover on an embed of your own message, or any message with Manage Messages | ✅ | `PATCH flags` with `SUPPRESS_EMBEDS`, optimistic with rollback; demo: X on a link embed, modal, Enter confirms, Shift-click removes at once |
| 4 | View Profile Picture | clicking the avatar in the full profile | ✅ | opens the media viewer at 4096 px; demo: full profile, avatar click opens the viewer |
| 5 | Copy Username by clicking it | profile popout and full profile | ✅ | click copies and shows the copied toast; demo |
| 6 | End Poll Now | message menu on your own poll that is still open | ✅ | `POST /polls/{id}/expire`, poll shown as ended at once, rolled back on error; the demo backend now creates, votes on and ends polls so the flow can be tried there |
| 7 | Reminders: Mark Complete and Edit Reminder | Remind Me submenu of a message that already has a reminder | ✅ | the submenu switches to Mark Complete plus an Edit Reminder group, and Bookmark is hidden while a reminder is set, as in the client |
| 8 | Formatting bar in the inline message editor | edit box of a message | ✅ | same bar, tracked per text box so the composer and the edit box never show it at once |
| 9 | Private thread "Anyone can invite" toggle | thread settings of a private thread | ✅ | switch in the thread overview, saved through the existing thread PATCH; unit test for the body |
| 10 | Quick reaction by typing `+:emoji:` | composer, reacts to the latest message | ✅ | same pattern as the client (`^\+:(.+?): *$`), custom emoji of your servers first, then standard shortcodes; falls back to sending the text when the emoji is unknown; unit tests |
| 11 | Fix your last message with `s/old/new/` (and `/g`) | composer | ✅ | edits the last message you can edit, deletes it when nothing is left, escapes with `\/` as in the client; unit tests |
| 12 | Spoiler channel gate | opening a channel flagged as a spoiler channel | ✅ | same screen as the age gate with the channel name, topic, Continue and Go Back; Re-hide Spoiler Channel in the channel menu; the demo flags #memes when `PHX_MOCK_SPOILER=1` |
| 13 | Spoiler channel notifications | desktop notifications from a spoiler channel | ✅ | the body becomes "Sent a message / an image / a GIF / a video / a message with attachments in a spoiler channel" |
| 14 | Unfocus This Person | call tile menu of the focused participant | ✅ | the entry flips to Unfocus and goes back to the grid |
| 15 | Show My Screen Share | call "more" menu while you stream | ✅ | hides your own stream tile like the camera toggle; unit test on the menu layout |
| 16 | Duplicate Channel label | channel menu | ✅ | the 2026 client renamed Clone Channel; mapped to its string |
| 17 | View Main Profile / View Per-server Profile | full profile overflow menu of someone with a server profile | ❌ | Phoenix merges the server and main profile into one record, so showing the main one alone needs a second profile fetch |
| 18 | Share Profile | profile overflow menu | ❌ | behind an experiment in the client, opens a share sheet; rarely seen |
| 19 | Ring / Stop Ringing a call participant | DM call tiles | ❌ | call writes are blocked for test builds, so it cannot be verified safely |

## Already present (checked, nothing to do)

Spellcheck Add to Dictionary / Remove from Dictionary, Show My Camera in calls, GIF favorites, skin tone picker, video playback speed, group DM creation, silent leave of a group DM, long text sent as `message.txt`, character counter, upload modify / spoiler / alt text, code block highlighting, reply to a status, bookmarks and reminder menus, scheduled messages, Up arrow edit, message and member context menus, `:` `#` `/` autocompletes, quick switcher, inbox, status menu, Friends, keyboard combos modal, profile popout to full profile, threads popout, search filters, channel notification menu.
