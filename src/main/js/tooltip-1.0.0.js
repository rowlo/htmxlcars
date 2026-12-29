// Opens the tooltips of lcars/components/tooltip.kte on hover, keyboard focus and tap.
//
// A trigger names its tooltip in data-lcars-tooltip="<id>". The script only shows and hides the popover: CSS places it, by
// anchor positioning on the trigger. All listeners are on the document, so content that htmx swaps in works by itself.
//
// Hover opens after 300 ms, keyboard focus at once. A tooltip stays open while the pointer or the focus is on its trigger or
// in it, and closes 250 ms after both left, so that the pointer can reach it. A tap opens it where the trigger does nothing
// else, and always when the tooltip is a panel (role="dialog"). Escape closes it.
(function () {
    'use strict'

    const openingDelay = 300
    const closingDelay = 250
    const closings = new WeakMap()
    let opening = null
    let closedByEscape = null

    const closest = function (node, selector) {
        return node instanceof Element ? node.closest(selector) : null
    }
    const triggerAt = function (node) {
        return closest(node, '[data-lcars-tooltip]')
    }
    const tooltipAt = function (node) {
        return closest(node, '.lcars-tooltip')
    }
    const tooltipOf = function (trigger) {
        return document.getElementById(trigger.dataset.lcarsTooltip)
    }
    const triggerOf = function (tooltip) {
        return document.querySelector('[data-lcars-tooltip="' + CSS.escape(tooltip.id) + '"]')
    }
    const isOpen = function (tooltip) {
        return tooltip.matches(':popover-open')
    }
    const openTooltips = function () {
        return document.querySelectorAll('.lcars-tooltip:popover-open')
    }

    const show = function (trigger) {
        const tooltip = tooltipOf(trigger)
        if (!tooltip || !trigger.isConnected) return
        clearTimeout(closings.get(tooltip))
        if (isOpen(tooltip)) return
        openTooltips().forEach(function (other) {
            if (!other.contains(trigger)) other.hidePopover()
        })
        tooltip.showPopover({source: trigger})
    }

    const isInUse = function (tooltip) {
        const trigger = triggerOf(tooltip)
        return [tooltip, trigger].some(function (element) {
            return element && (element.matches(':hover') || element.contains(document.activeElement))
        })
    }

    const closeSoon = function (tooltip) {
        if (!tooltip || !isOpen(tooltip)) return
        clearTimeout(closings.get(tooltip))
        closings.set(tooltip, setTimeout(function () {
            if (isOpen(tooltip) && !isInUse(tooltip)) tooltip.hidePopover()
        }, closingDelay))
    }

    document.addEventListener('pointerover', function (event) {
        const trigger = triggerAt(event.target)
        if (event.pointerType === 'touch' || !trigger || triggerAt(event.relatedTarget) === trigger) return
        clearTimeout(opening)
        opening = setTimeout(show, openingDelay, trigger)
    })

    document.addEventListener('pointerout', function (event) {
        const trigger = triggerAt(event.target)
        if (trigger && triggerAt(event.relatedTarget) !== trigger) {
            clearTimeout(opening)
            closeSoon(tooltipOf(trigger))
        }
        closeSoon(tooltipAt(event.target))
    })

    document.addEventListener('focusin', function (event) {
        const returned = event.target === closedByEscape
        closedByEscape = null
        if (!returned && event.target.matches('[data-lcars-tooltip]:focus-visible')) show(event.target)
    })

    document.addEventListener('focusout', function (event) {
        const trigger = triggerAt(event.target)
        if (trigger) closeSoon(tooltipOf(trigger))
        closeSoon(tooltipAt(event.target))
    })

    document.addEventListener('click', function (event) {
        const trigger = triggerAt(event.target)
        const tooltip = trigger && tooltipOf(trigger)
        if (!tooltip) return
        if (tooltip.getAttribute('role') === 'dialog' || !trigger.matches('a, button')) show(trigger)
    })

    // A touch screen has no pointer that leaves.
    document.addEventListener('pointerdown', function (event) {
        clearTimeout(opening)
        openTooltips().forEach(function (tooltip) {
            if (!tooltip.contains(event.target) && triggerAt(event.target) !== triggerOf(tooltip)) tooltip.hidePopover()
        })
    })

    document.addEventListener('keydown', function (event) {
        if (event.key !== 'Escape') return
        clearTimeout(opening)
        openTooltips().forEach(function (tooltip) {
            const trigger = triggerOf(tooltip)
            const heldFocus = tooltip.contains(document.activeElement)
            tooltip.hidePopover()
            if (heldFocus && trigger) {
                closedByEscape = trigger
                trigger.focus()
            }
        })
    })
})()
