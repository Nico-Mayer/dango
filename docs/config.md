# Dango configuration

Every file in the config directory and every setting in it. Generated from the code; do not edit by hand.

## config.toml

Every setting is optional; anything left out uses its built-in default. Dango keeps keys it does not know, but this schema flags them.

### Top level

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `ai` | object |  |  | Settings for the AI extension. |
| `applications` | object |  |  | Settings for the Applications extension. |
| `calculator` | object |  |  | Settings for the Calculator extension. |
| `clipboard` | object |  |  | Settings for the Clipboard History extension. |
| `display` | object |  |  | Settings for the Display extension. |
| `extensions` | map of [Extension table](#extension-table) |  |  | Extensions that are not built in, keyed by extension id: enabled state, aliases, hotkeys, and any setting of the extension's own. |
| `games` | object |  |  | Settings for the Games extension. |
| `hyperkey` | [Hyperkey](#hyperkey) |  |  | CapsLock, remapped to act as the hyper modifier system-wide. On macOS it uses F18, so a hotkey with `f18` does not work while it is on. |
| `launcher` | [Launcher](#launcher) |  |  | Settings of the launcher itself. |
| `permissions` | object |  |  | Settings for the Permissions extension. |
| `quicklinks` | object |  |  | Settings for the Quicklinks extension. |
| `screenshots` | object |  |  | Settings for the Screenshots extension. |
| `snippets` | object |  |  | Settings for the Snippets extension. |
| `system` | object |  |  | Settings for the System extension. |
| `theme` | [Theme setting](#theme-setting) |  |  | The theme to use. One name always shows that theme. A table with `light` and `dark` follows the system. A name is `dark`, `light`, or a file in `themes` without `.toml`. |
| `updates` | object |  |  | Settings for the Updates extension. |
| `version` | integer |  |  | The config schema version. Leave it at 1. |
| `window-management` | object |  |  | Settings for the Window Management extension. |

### `ai`

Settings for the AI extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | map of [AI command settings](#ai-command-settings) |  |  | Per-command settings, keyed by command id. A command id the extension does not ship defines a new command. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `provider` | string |  |  | The provider a command uses when it names none. |
| `providers` | map of [Provider settings](#provider-settings) |  |  | Model services, keyed by the name commands refer to them by. That name is also the key its API key is filed under in auth.toml. |
| `thinking` | string | `off` | `off`, `low`, `medium`, `high` | How hard the model thinks when a command does not say. |

### `ai.commands`

Per-command settings, keyed by command id. A command id the extension does not ship defines a new command.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `explain` | [AI command settings](#ai-command-settings) |  |  | Settings for the explain command. |
| `fix-spelling` | [AI command settings](#ai-command-settings) |  |  | Settings for the fix-spelling command. |
| `improve-writing` | [AI command settings](#ai-command-settings) |  |  | Settings for the improve-writing command. |
| `make-longer` | [AI command settings](#ai-command-settings) |  |  | Settings for the make-longer command. |
| `make-professional` | [AI command settings](#ai-command-settings) |  |  | Settings for the make-professional command. |
| `make-shorter` | [AI command settings](#ai-command-settings) |  |  | Settings for the make-shorter command. |
| `make-simpler` | [AI command settings](#ai-command-settings) |  |  | Settings for the make-simpler command. |
| `summarize` | [AI command settings](#ai-command-settings) |  |  | Settings for the summarize command. |
| `translate` | [AI command settings](#ai-command-settings) |  |  | Settings for the translate command. |

### `applications`

Settings for the Applications extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `hotkeys` | map of [Application settings](#application-settings) |  |  | Applications bound to global hotkeys, keyed by the name Dango shows for the application in root search. |

### `calculator`

Settings for the Calculator extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `clipboard`

Settings for the Clipboard History extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `entries` | integer | `500` |  | How many entries the history keeps. |
| `entry-megabytes` | integer | `16` |  | The largest single entry kept, in megabytes. |
| `excluded-applications` | array | `1Password`, `Bitwarden`, `Dashlane`, `Enpass`, `KeePassXC`, `Keeper`, `LastPass`, `NordPass`, `Proton Pass`, `Secrets`, `Strongbox` |  | Applications whose copies are never recorded, matched ignoring case. |
| `primary-action` | string | `paste` | `paste`, `copy` | What Enter does to an entry: paste it into the previous app, or only copy it. |
| `total-megabytes` | integer | `256` |  | The most the whole history may use, in megabytes. |

### `clipboard.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `history` | [Command settings](#command-settings) |  |  | Settings for the history command. |

### `display`

Settings for the Display extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `monitors` | string | `all` | `all`, `pointer` | Which monitors the brightness commands change. "all" changes every external monitor, "pointer" only the one under the mouse pointer. Default "all". |
| `schedule` | [Brightness schedule](#brightness-schedule) |  |  | Sets monitor brightness through the day along a curve. Absent means off. A brightness command holds its level until the next point where the curve changes. |

### `display.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `decrease-brightness` | [Command settings](#command-settings) |  |  | Settings for the decrease-brightness command. |
| `display-status` | [Command settings](#command-settings) |  |  | Settings for the display-status command. |
| `increase-brightness` | [Command settings](#command-settings) |  |  | Settings for the increase-brightness command. |

### `games`

Settings for the Games extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `games.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `search` | [Command settings](#command-settings) |  |  | Settings for the search command. |

### `permissions`

Settings for the Permissions extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `quicklinks`

Settings for the Quicklinks extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `favicons` | boolean | `true` |  | Show each quicklink with its site's icon. Off stops Dango fetching from those sites. |

### `quicklinks.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `create` | [Command settings](#command-settings) |  |  | Settings for the create command. |
| `search` | [Command settings](#command-settings) |  |  | Settings for the search command. |

### `screenshots`

Settings for the Screenshots extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |
| `folders` | array |  |  | Folders to look for screenshots in, instead of the one your system saves screenshots to. A path may start with `~` for your home folder. |

### `screenshots.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `copy-latest` | [Command settings](#command-settings) |  |  | Settings for the copy-latest command. |
| `paste-latest` | [Command settings](#command-settings) |  |  | Settings for the paste-latest command. |
| `search` | [Command settings](#command-settings) |  |  | Settings for the search command. |

### `snippets`

Settings for the Snippets extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `snippets.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `create` | [Command settings](#command-settings) |  |  | Settings for the create command. |
| `search` | [Command settings](#command-settings) |  |  | Settings for the search command. |

### `system`

Settings for the System extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `system.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `empty-trash` | [Command settings](#command-settings) |  |  | Settings for the empty-trash command. |
| `lock` | [Command settings](#command-settings) |  |  | Settings for the lock command. |
| `open-config` | [Command settings](#command-settings) |  |  | Settings for the open-config command. |
| `quit-application` | [Command settings](#command-settings) |  |  | Settings for the quit-application command. |
| `sleep` | [Command settings](#command-settings) |  |  | Settings for the sleep command. |

### `updates`

Settings for the Updates extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `updates.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `check` | [Command settings](#command-settings) |  |  | Settings for the check command. |

### `window-management`

Settings for the Window Management extension.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | object |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### `window-management.commands`

Per-command settings, keyed by command id.

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `almost-maximize` | [Command settings](#command-settings) |  |  | Settings for the almost-maximize command. |
| `bottom-half` | [Command settings](#command-settings) |  |  | Settings for the bottom-half command. |
| `bottom-left-quarter` | [Command settings](#command-settings) |  |  | Settings for the bottom-left-quarter command. |
| `bottom-right-quarter` | [Command settings](#command-settings) |  |  | Settings for the bottom-right-quarter command. |
| `center` | [Command settings](#command-settings) |  |  | Settings for the center command. |
| `center-half` | [Command settings](#command-settings) |  |  | Settings for the center-half command. |
| `center-third` | [Command settings](#command-settings) |  |  | Settings for the center-third command. |
| `left-half` | [Command settings](#command-settings) |  |  | Settings for the left-half command. |
| `left-third` | [Command settings](#command-settings) |  |  | Settings for the left-third command. |
| `make-larger` | [Command settings](#command-settings) |  |  | Settings for the make-larger command. |
| `make-smaller` | [Command settings](#command-settings) |  |  | Settings for the make-smaller command. |
| `maximize` | [Command settings](#command-settings) |  |  | Settings for the maximize command. |
| `next-display` | [Command settings](#command-settings) |  |  | Settings for the next-display command. |
| `reasonable-size` | [Command settings](#command-settings) |  |  | Settings for the reasonable-size command. |
| `right-half` | [Command settings](#command-settings) |  |  | Settings for the right-half command. |
| `right-third` | [Command settings](#command-settings) |  |  | Settings for the right-third command. |
| `top-half` | [Command settings](#command-settings) |  |  | Settings for the top-half command. |
| `top-left-quarter` | [Command settings](#command-settings) |  |  | Settings for the top-left-quarter command. |
| `top-right-quarter` | [Command settings](#command-settings) |  |  | Settings for the top-right-quarter command. |

### Extension table

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `commands` | map of [Command settings](#command-settings) |  |  | Per-command settings, keyed by command id. |
| `enabled` | boolean |  |  | Whether the extension runs. Absent means enabled. |

### Hyperkey

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `enabled` | boolean | `false` |  | Whether CapsLock acts as the hyper modifier. Default false. |
| `shift` | boolean |  |  | Whether Shift is part of the combination. Default true; false emits Ctrl+Alt+Super, which leaves typed characters unshifted. |
| `tap` | string |  | `space`, `enter`, `return`, `tab`, `escape`, `esc`, `backspace`, `delete` and 78 more | A key to send on a quick, solitary tap of the hyperkey, such as `escape`. A hold, or a press with another key, still acts as the modifier. Leave it out for no tap action. |

### Launcher

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `autostart` | boolean |  |  | Start Dango when you log in, on the machine that reads this file. Default false. A development build or a sandbox ignores it. |
| `display` | string |  | `pointer`, `primary` | The display the launcher and its notice open on. "pointer" is the display under the mouse pointer, "primary" is your main display. Default "pointer". |
| `hotkey` | [Hotkey](#hotkey) |  |  | The chord that summons the launcher. Default alt+space, which is Option+Space on macOS. |
| `open-list` | boolean |  |  | Show the list of suggestions whenever the prompt is empty, not only after you press Down. Escape on an empty prompt then hides the launcher. Default false. |
| `reset-after-seconds` | integer |  |  | Seconds the launcher keeps what you were doing after it is hidden by the hotkey or by losing focus. Pressing the hotkey again within this time continues where you left off. Default 60. 0 resets to root search at once. |

### Theme setting

The theme to use. One name always shows that theme. A table with `light` and `dark` follows the system. A name is `dark`, `light`, or a file in `themes` without `.toml`.

One of:

- string
- [Theme per appearance](#theme-per-appearance)

### Provider settings

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `base-url` | string |  |  | Where the service lives. Anthropic needs none; an OpenAI-compatible endpoint always does; Ollama defaults to the local one. |
| `kind` | string |  | `anthropic`, `openai`, `ollama`, `claude`, `pi` | The protocol a provider speaks. `openai` covers any OpenAI-compatible endpoint, such as OpenRouter, LM Studio, or vLLM. `claude` and `pi` run that CLI with the sign-in it already has. |
| `model` | string |  |  | The model used by a command that names this provider but no model. Optional for `claude` and `pi`, which then use their own default. |
| `path` | string |  |  | Absolute path to the program, for `claude` and `pi`. Without it Dango looks on PATH and in the usual install folders. |

### AI command settings

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `alias` | string |  |  | A short alias that matches this command in root search. |
| `enabled` | boolean |  |  | Whether the command is offered. Absent means yes; false removes a command the extension ships. |
| `hotkey` | [Hotkey](#hotkey) |  |  | A global hotkey that runs this command from anywhere. The command shows its view. |
| `model` | string |  |  | The model this command uses. Absent falls back to the provider's model. |
| `output` | [Output](#output) |  |  | What becomes of the answer: shown in the launcher, pasted into the previous app, or copied. Default view. |
| `prompt` | string |  |  | What the model is asked, as a template. Placeholders: {{ selection }}, {{ clipboard }}, and any other name, which the launcher asks for. |
| `provider` | string |  |  | The provider this command uses, by its name under providers. Absent falls back to the extension's default provider. |
| `thinking` | string |  | `off`, `low`, `medium`, `high` | How hard the model thinks before answering. Absent falls back to the extension's default level. |
| `title` | string |  |  | The title root search shows. Needed for a command the file defines from nothing. |

### Application settings

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `hotkey` | [Hotkey](#hotkey) |  |  | The chord that opens the application, or brings it to the front. |
| `name` | [Application name](#application-name) |  |  | The application's shown name when it differs from the key, either one string or one per platform. A side with no value means the entry is skipped on that platform. |

### Command settings

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `alias` | string |  |  | A short alias that matches this command in root search. |
| `enabled` | boolean |  |  | Whether the command is offered. Absent means yes; false removes a command the extension ships. |
| `hotkey` | [Hotkey](#hotkey) |  |  | A global hotkey that runs this command from anywhere. A no-view command runs without showing the launcher; a view command shows its view. |

### Brightness schedule

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `curve` | list of [Curve point](#curve-point) |  |  | The points of the curve, in any order. Brightness moves in a straight line from each point to the next, also over midnight. |
| `latitude` | number |  |  | Where you are, in degrees north of the equator. South is negative. |
| `longitude` | number |  |  | Where you are, in degrees east of Greenwich. West is negative. |
| `scale-percent` | map of integer |  |  | How much of the curve's level each monitor gets, from 1 to 100, keyed by the monitor's name as your display settings show it. A monitor not named gets 100. |

### Hotkey

A hotkey: one chord that works on both platforms, such as `mod+shift+k` where `mod` is Cmd on macOS and Ctrl on Windows, or a chord per platform. The key is a physical position, so a non-US layout does not move it.

A chord is one or more modifiers joined with `+`, then one key, all lowercase. A function key from `f1` to `f20` can also stand alone.

- Modifiers: `mod`, `ctrl`, `control`, `alt`, `opt`, `option`, `shift`, `meta`, `cmd`, `command`, `super`, `win`, `windows`, `hyper`.
- Keys: a letter, a digit, or one of `space`, `enter`, `return`, `tab`, `escape`, `esc`, `backspace`, `delete`, `del`, `up`, `down`, `left`, `right`, `home`, `end`, `pageup`, `pagedown`, `comma`, `period`, `dot`, `slash`, `backslash`, `semicolon`, `quote`, `backquote`, `grave`, `minus`, `equal`, `leftbracket`, `rightbracket`, `f1`, `f2`, `f3`, `f4`, `f5`, `f6`, `f7`, `f8`, `f9`, `f10`, `f11`, `f12`, `f13`, `f14`, `f15`, `f16`, `f17`, `f18`, `f19`, `f20`.

Or an object with a `macos` and a `windows` chord; a missing side means no binding there.

### Theme per appearance

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `dark` | string |  |  | The theme used when the system is dark. |
| `light` | string |  |  | The theme used when the system is light. |

### Application name

An application's shown name: one string for both platforms, or one per platform, the same two shapes a hotkey may take.

One of:

- string
- [Per-platform value](#per-platform-value)

### Curve point

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `at` | string |  |  | When the point falls: a time like "23:00", or sunrise, noon, or sunset with an optional offset like "sunset-30m" or "sunrise+1h". |
| `percent` | integer |  |  | Brightness at this point, from 0 to 100. |

### Per-platform value

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `macos` | string |  |  | The value on macOS. |
| `windows` | string |  |  | The value on Windows. |

## snippets.toml

Snippets, each a table keyed by its id. Dango adds, edits, and removes them from the launcher and keeps your comments and order.

### Top level

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `version` | integer |  |  | The file's schema version. Leave it at 1. |
| `<name>` | [Snippet](#snippet) |  |  | A snippet, keyed by its id. |

### Snippet

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `keyword` | string |  |  | Typing this anywhere expands the snippet in place. Not allowed on a snippet that asks for input. |
| `name` | string |  |  | The title shown in the launcher. |
| `template` | string |  |  | The text to insert. Placeholders such as `{{ date }}` are filled in when the snippet is used. |

## quicklinks.toml

Quicklinks, each a table keyed by its id. Dango adds, edits, and removes them from the launcher and keeps your comments and order.

### Top level

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `version` | integer |  |  | The file's schema version. Leave it at 1. |
| `<name>` | [Quicklink](#quicklink) |  |  | A quicklink, keyed by its id. |

### Quicklink

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `browser` | string |  | `chrome`, `edge`, `firefox`, `brave`, `safari` | The browser to open it in. Left out, the default browser opens it. |
| `fallback` | boolean |  |  | Offers it below every search, with the typed text as `{{ query }}`. The URL must ask for nothing else. |
| `name` | string |  |  | The title shown in the launcher. |
| `url` | string |  |  | The URL to open. `{{ query }}` asks for text and places it in the URL. |

## auth.toml

API keys for hosted AI providers, keyed by the provider's name in config.toml. Dango only reads this file. Keep it out of git.

### Top level

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `version` | integer |  |  | The file's schema version. Leave it at 1. |
| `<name>` | string |  |  | The provider's API key. |

## themes/<name>.toml

One theme. Every colour is required, as `#rrggbb` or `#rrggbbaa`. Save it as `themes/<name>.toml` and name it in `theme` in config.toml.

### Top level

| Setting | Type | Default | Values | Description |
| --- | --- | --- | --- | --- |
| `accent` | string |  |  | Focus borders, the loading sweep, and accent tags. |
| `blocked` | string |  |  | Status dot when input is needed. |
| `border` | string |  |  | Lines and dividers. |
| `chrome` | string |  |  | Fill of the ActionBar. |
| `danger` | string |  |  | Failures and destructive actions. |
| `dim` | string |  |  | Placeholder text. |
| `done` | string |  |  | Status dot on success. |
| `foreground` | string |  |  | Main text. |
| `hover` | string |  |  | Fill of the row, tile, or action under the pointer. |
| `idle` | string |  |  | Status dot of a queued step. |
| `input` | string |  |  | Border of a form control. |
| `muted` | string |  |  | Secondary text. |
| `popover` | string |  |  | Fill of the SearchBar, the card, the action panel, and the notice. |
| `raised` | string |  |  | Fill of tiles, loading shapes, and progress tracks. |
| `selected` | string |  |  | Fill of the selected row, tile, or action. |
| `selection` | string |  |  | Fill behind selected text. |
| `shadow` | string |  |  | Shadow of the SearchBar, the card, and the action panel. |
| `surface` | string |  |  | Fill of form controls. |
| `version` | integer |  |  | The file's schema version. Leave it at 1. |
| `working` | string |  |  | Status dot and progress fill while work runs. |

### Built-in themes

`dark` and `light` need no file. To start your own theme, copy one of them into a file and change the colours.

`dark`:

```toml
#:schema ../.schemas/theme.schema.json
chrome = "#141518"
surface = "#1b1c20"
popover = "#1f2024"
raised = "#26282d"
hover = "#ffffff0d"
selected = "#ffffff14"
selection = "#a7b4c647"
border = "#ffffff12"
input = "#ffffff21"
foreground = "#ececee"
muted = "#9a9ca4"
dim = "#6c6f77"
accent = "#a7b4c6"
working = "#7aa2f7"
blocked = "#e6a85a"
done = "#7fc48a"
idle = "#6c6f77"
danger = "#ef7a6e"
shadow = "#00000080"
```

`light`:

```toml
#:schema ../.schemas/theme.schema.json
chrome = "#f3f2ef"
surface = "#ffffff"
popover = "#ffffff"
raised = "#efeeea"
hover = "#0000000a"
selected = "#0000000f"
selection = "#5b6b8238"
border = "#00000014"
input = "#00000026"
foreground = "#1c1c1f"
muted = "#62646b"
dim = "#8d8f95"
accent = "#5b6b82"
working = "#3b6fd0"
blocked = "#b8742a"
done = "#3f8a4c"
idle = "#8d8f95"
danger = "#c8473b"
shadow = "#00000030"
```
