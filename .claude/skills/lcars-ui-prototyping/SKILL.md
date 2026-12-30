---
name: lcars-ui-prototyping
description: Use before building a new htmxlcars component with new CSS, or when the human wants to compare layouts or styles. The human picks from live prototypes on the real stylesheets, then the winner is built. Skip it for a fix, or when existing components solve the task.
---

# LCARS UI prototyping

A UI described in words is built wrong in ways nobody notices until a screenshot. So the human picks a new design from live prototypes: one HTML page per question, on the real stylesheets, with a picker for layout, style, theme, red alert and width.

## Rules

1. **Layout and style are two separate choices.** Layout is the structure: what goes where. Style is the look: color, shape, type. Every style combines with every layout, so a style targets the classes that all layouts share.
2. **Layout 1 with style A is the nearest existing component**, unchanged. The others are alternatives to it. Round 1 has two to five of each; every later round asks one question about the winner.
3. **Real stylesheets.** The workspace links `components/css`. A variant's own rules go in the `<style>` block.
4. **Copy rendered markup** from `jvm/build/gallery/*.html`, never the `.kte`: a template leaves out what its parameters add.
5. **Colors are roles of the theme** (`--lcars-theme-…`). Judge every design in Voyager, in `uss-na` (dark blocks), in a CRT theme (one color only, so color alone says nothing) and in red alert.
6. **Judge it at 390 px too**, empty, and with a long text.
7. **The prototype stays out of the repository.** Its script only mocks behavior; the component needs htmx or a native element.

## Steps

1. `.claude/skills/lcars-ui-prototyping/scripts/prototype-workspace.sh <scratchpad>/proto [port]`, in the background.
2. Fill `LAYOUTS`, `STYLES`, `BUILD`, `DATA` and the CSS blocks in `index.html`.
3. Check every combination yourself in a browser, then give the human the URL, a table of the variants and the question of the round. Keep the last round as `round<n>.html`.
4. Build the winner with the exact values of the prototype, put it on a gallery page, and compare its screenshots with the prototype (`verify-gallery`).
5. Stop the server.
