# Advanced config

Most settings are in the apps: Settings in the desktop and the browser, `/settings` in the
terminal. The keys below are not. They tune how the core spends tokens and handles
failures. The defaults suit most work, so they live only in `config.yml`
(`~/.config/duskcode/config.yml`), under `limits:`. A value outside its bounds is refused
when the file loads, and the error names the key.

```yaml
limits:
  stub_keep_steps: 12
  failure_stop_at: 10
```

The core reads the file when it starts, and again whenever an app saves a setting, so a
hand edit is kept and applies from then on.

## Old tool results

| Key | Default | Bounds | What it does |
|---|---|---|---|
| `stub_results` | `true` | | Sends old tool results as short stubs that say how to get them back, instead of word for word on every request. The full text stays stored. |
| `stub_keep_steps` | `8` | 2 to 50 | Steps, newest first, whose tool results are always sent whole. |
| `stub_min_tokens` | `200` | 50 to 4000 | Tool results smaller than this, in estimated tokens, are always sent whole. |
| `drop_old_outputs` | `false` | | When you send a message, the outputs of tool calls from earlier turns go to the model as stubs, whatever their size or the cache. The chat still shows them whole. |
| `drop_keep_turns` | `1` | 1 to 5 | Turns, the new one included, whose outputs `drop_old_outputs` keeps whole. |

## Compaction

Auto-compaction itself and the point it starts at are in Settings > Chat. These keys
change how a compaction is written.

| Key | Default | Bounds | What it does |
|---|---|---|---|
| `compact_tail` | `true` | | Summarizes only the older part of the context and keeps the newest messages word for word. |
| `compact_tail_tokens` | `16000` | 2000 to 64000 | The most the kept tail holds, in estimated tokens; never more than a fifth of the model's input limit. |
| `compact_early` | `true` | | Also compacts between turns once the context passes 60% of the input limit, so the summary is written in the pause. |
| `shrink_context` | `true` | | When the compaction request itself is too large for the model, summarizes the older half of the context instead. |

## Repeated failures

The same error coming back within a turn, through calls that differ, climbs a ladder: a
note to the model, then a request for a different plan, then the end of the turn. The
three counts must rise in this order.

| Key | Default | Bounds | What it does |
|---|---|---|---|
| `failure_ladder` | `true` | | Switches the ladder on or off. |
| `failure_note_at` | `3` | 2 to 50 | Times the same error comes back before the model is told to stop varying the call. |
| `failure_replan_at` | `5` | 2 to 50 | Times before the model is asked for a different plan. |
| `failure_stop_at` | `8` | 2 to 50 | Times before the turn ends as failed. |

## Command output

| Key | Default | What it does |
|---|---|---|
| `shape_output` | `true` | Sends the output of known programs (cargo, pytest, npm, git transfers) without passing tests, progress and repeats, with a note on how to read it whole. The full output stays stored. |
