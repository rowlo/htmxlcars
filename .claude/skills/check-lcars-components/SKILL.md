---
name: check-lcars-components
description: Use before adding a template, a CSS class or a new HTML pattern to htmxlcars, or when building a page with it in an app. Finds the component that already covers the need, and decides between composing, extending and creating.
---

# Check the LCARS components first

1. List `components/jte/lcars/{layouts,components,widgets}`. Each template opens with its parameters and a comment on what it is for. The table in `README.md` is the overview, the gallery shows them all.
2. Decide:

| Situation | Do |
|---|---|
| A component covers it | Use it. |
| Content differs | Compose through its `Content` slots. No file changes. |
| A slot, variant or attribute is missing that other callers need, too | Add an optional parameter with a default that changes nothing for today's callers. |
| Only one caller needs it | Write it in the app, on the LCARS classes and custom properties. |
| Nothing fits and the pattern is generic | New component: `lcars-ui-prototyping` first. |

3. Tell the human which of these it is, and why, before you extend or create a component.

A new component needs all of this: the template with a comment, its CSS in the part file of its group (`bar`, `button`, `form`, `block`, `feedback`, `layout`, `text`), a place on a gallery page, a row in the README, and a green `verify-gallery`.
