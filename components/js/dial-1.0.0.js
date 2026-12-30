// Makes the slices of lcars/components/dial-ring.kte choosable: by click, by press and sweep, by Space and Enter.
//
// A ring is a [data-lcars-dial-ring] element with role="checkbox" slices and one hidden checkbox for each, by which the
// form around it posts. The script keeps the two in step. A sweep gives every slice of the ring that the pointer passes the
// state that the first one took. In a ring with data-lcars-dial-ring="single" a chosen slice releases the others.
// After each gesture that changed something the ring sends one "lcars-dial-change" event, for hx-trigger on the form.
// All listeners are on the document, so a dial that htmx swaps in works by itself.
(function () {
    'use strict'

    let sweep = null

    const sliceAt = function (node) {
        return node instanceof Element ? node.closest('[data-lcars-dial-ring] [role="checkbox"]:not([aria-disabled="true"])') : null
    }
    const ringOf = function (slice) {
        return slice.closest('[data-lcars-dial-ring]')
    }
    const isChosen = function (slice) {
        return slice.getAttribute('aria-checked') === 'true'
    }

    const apply = function (slice, chosen) {
        slice.setAttribute('aria-checked', String(chosen))
        ringOf(slice).querySelectorAll('input').forEach(function (input) {
            if (input.value === slice.dataset.lcarsValue) input.checked = chosen
        })
    }

    // Answers whether anything changed.
    const choose = function (slice, chosen) {
        if (isChosen(slice) === chosen) return false
        const ring = ringOf(slice)
        if (chosen && ring.dataset.lcarsDialRing === 'single') {
            ring.querySelectorAll('[aria-checked="true"]').forEach(function (other) {
                apply(other, false)
            })
        }
        apply(slice, chosen)
        return true
    }

    const announce = function (ring) {
        ring.dispatchEvent(new Event('lcars-dial-change', {bubbles: true}))
    }

    document.addEventListener('pointerdown', function (event) {
        const slice = sliceAt(event.target)
        if (!slice || event.button !== 0) return
        // No text selection while sweeping. This also keeps the browser from moving the focus, so do that here.
        event.preventDefault()
        slice.focus({preventScroll: true})
        const chosen = !isChosen(slice)
        sweep = {ring: ringOf(slice), chosen: chosen, changed: choose(slice, chosen)}
    })

    document.addEventListener('pointermove', function (event) {
        if (!sweep) return
        const slice = sliceAt(document.elementFromPoint(event.clientX, event.clientY))
        if (slice && ringOf(slice) === sweep.ring && choose(slice, sweep.chosen)) sweep.changed = true
    })

    const endSweep = function () {
        const finished = sweep
        sweep = null
        if (finished && finished.changed) announce(finished.ring)
    }
    document.addEventListener('pointerup', endSweep)
    document.addEventListener('pointercancel', endSweep)

    document.addEventListener('keydown', function (event) {
        const slice = event.key === ' ' || event.key === 'Enter' ? sliceAt(event.target) : null
        if (!slice) return
        event.preventDefault()
        choose(slice, !isChosen(slice))
        announce(ringOf(slice))
    })
})()
