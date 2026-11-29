# Mechanics sheet

The behaviour and default values Wispbar follows. Values marked **tentative** are working choices that may be tuned.
`mechanics.json` holds the same values in machine-readable form.

## Ranking (frecency)
- Every item stores a `frecency_date` (seconds). A visit stores `now + 5,740,291.75 s`
  (equals 10 days × log2(100)).
- Decay: `factor = exp(min((frecency_date − now) / 86400 × ln2/10, 709.78))`, clamped to at least 1.
  So weight halves every **10 days**.
- Combining an old score with a new visit: `score = decayed_old + 100`, stored back as
  `now + 10 d × log2(score)` (**tentative**).
- Items with no visits sort after visited ones; ties by name.

## Window Management
Anchor + percent of the visible screen frame (menu bar and Dock excluded):
| command | anchor | width % | height % | offset |
|---|---|---|---|---|
| Left/Right Half | center-left / center-right | 50 | 100 | |
| Top/Bottom Half | top-center / bottom-center | 100 | 50 | |
| Center Half | center | 50 | 100 | |
| First/Center/Last Third | left/center/right | 33 | 100 | |
| First/Center/Last Two Thirds | left/center/right | 67 | 100 | |
| First/Center/Last Three Fourths | left/center/right | 75 | 100 | |
| Top/Middle/Bottom Third | top/center/bottom | 100 | 33 | |
| Top/Bottom Two Thirds | top/bottom | 100 | 67 | |
| Top/Bottom Three Fourths | top/bottom | 100 | 75 | |
| Top/Bottom Center Two Thirds | top/bottom-center | 67 | 67 | |
| First/Second/Third/Last Fourth | left (x+0/25/50) / right | 25 | 100 | x offset 25% steps |
| Top First/Second/Third/Last Fourth | top (y+0/25/50) / bottom | 100 | 25 | y offset 25% steps |
| Quarters | corners | 50 | 50 | |
| Sixths | top/bottom × left/center/right | 33 | 50 | |
- Maximize = 100×100; Almost Maximize = centred at **90%** (choices 60/70/80/90).
- Reasonable Size = centred **60%** of the screen, at most **1024×900**.
- Make Smaller / Larger / Nudge: step **32 px** (choices 16/32/64/128); Make Smaller stops at **25%** of the screen.
- Window gap and screen gap default **0** (choices 0, 8, 16, 32, 64, 128).
- Cycling default `sizes`: repeating a half command cycles ½ → ⅔ → ⅓.
- Restore returns the window to its frame before the last command.

## Clipboard History
- Keep history for: 5 min, 1 h, 1 day, **1 week (default)**, 1 month, 3 months, 6 months, 1 year, unlimited.
- Primary action: copy, then the person presses ⌘V (pasting directly into another app needs
  accessibility rights — **limit**).
- Duplicates move to the top (**tentative**).
- Clipboard is polled every **0.5 s** (**tentative**).

## Emoji & Symbols
- Grid of **8 columns** (default). Sort: pinned, then used (frecency), then unused, then name length
  (`ORDER BY sort_unpinned, sort_pin, sort_tier, sort_unused, sort_frecency, sort_length, sort_id`).

## Snippets
- Max length **65,536** characters ("Snippet length limit exceeded").
- Placeholders: `{clipboard}`, `{clipboard offset=N}`, `{cursor}`, `{date}`, `{time}`, `{datetime}`,
  `{date format="yyyy-MM-dd"}`, `{uuid}`, `{argument name="x"}`, `{snippet name="Other"}`.
- Auto-expansion by typing a keyword in any app needs a system keyboard hook — **not implemented**; the snippet
  is copied with its placeholders filled in.

## Quicklinks
- Link with `{argument name="..."}` (also `{argument}` / `{query}`) filled from the text after the quicklink name;
  values are URL-encoded for web links. Opened with the system `open`.

## Calculator
- Arithmetic, percent, powers, functions; unit conversions; rem→px rate **16**; work hours per day **8**.
  Currency/flights/weather need online data — **not implemented**.
- Conversions show at most **4** decimals (**tentative**).

## File Search
- Defaults: hidden files off, respect ignore files on; ignored: `*.tmp`, `*.temp`, `node_modules`, `tmp`, `temp`,
  `Cache(s)`, `Library/Application Support`.
- Scope: home folder (names only, bounded walk).

## Launcher
- Searches applications in /Applications, /System/Applications, ~/Applications, plus every command above.
- Window width **750**, header **52**, footer **42**. Height **475** and row height **40** are **tentative**.
