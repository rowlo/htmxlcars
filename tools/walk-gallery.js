// Walks the served gallery in a real browser: the htmx round trips and the native behavior that a rendered page cannot prove.
// Run by tools/walk-gallery.sh.

const assert = require("node:assert/strict")
const { chromium } = require("playwright")

const BASE = process.env.BASE
const PHONE = { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true }

const steps = {
    async "a tab asks the server and comes back selected, with the focus on it"(page) {
        await page.goto(`${BASE}/feedback.html`)
        await page.getByRole("tab", { name: "Engineering" }).click()
        await page.getByText("The server rendered the engineering.").waitFor()
        assert.equal(await page.getByRole("tab", { selected: true }).textContent(), "Engineering")
        assert.equal(await page.evaluate(() => document.activeElement.id), "decks-engineering")
    },
    async "a dialog opens and closes without a script"(page) {
        await page.goto(`${BASE}/feedback.html`)
        const dialog = page.getByRole("dialog", { name: "Eject the core?" })
        for (const close of [() => page.keyboard.press("Escape"), () => dialog.getByRole("button", { name: "Cancel" }).click(), () => dialog.getByRole("button", { name: "Eject" }).click()]) {
            await page.getByRole("button", { name: "Eject the core" }).click()
            await dialog.waitFor()
            await close()
            await dialog.waitFor({ state: "hidden" })
        }
    },
    async "a choice and a slider post the whole form"(page) {
        await page.goto(`${BASE}/live.html`)
        await page.getByRole("radio", { name: "Surplus" }).check()
        await page.getByRole("heading", { name: "Mode: SURPLUS" }).waitFor()
        await page.getByRole("slider").focus()
        await page.keyboard.press("ArrowRight")
        await page.getByText("11 A").waitFor()
        // htmx 4.0.0 left a control with an id at its old value.
        assert.equal(await page.getByRole("slider").inputValue(), "11")
        assert.ok(await page.getByRole("radio", { name: "Surplus" }).isChecked(), "the slider's request lost the mode")
        assert.equal(await page.evaluate(() => document.activeElement.id), "amperes")
    },
    async "a dial takes a click, a sweep and a key, and posts them"(page) {
        await page.goto(`${BASE}/live.html`)
        const slice = (name) => page.getByRole("checkbox", { name, exact: true })
        const text = (expected) => page.waitForFunction((value) => document.querySelector("#schedule-text").textContent === value, expected)
        const middle = async (name) => page.evaluate((id) => {
            const label = document.getElementById(id).nextElementSibling.getBoundingClientRect()
            return [label.x + label.width / 2, label.y + label.height / 2]
        }, name)
        await page.locator("#schedule").scrollIntoViewIfNeeded()
        await text("Charge on Monday and Wednesday, 9:00–12:00.")
        assert.deepEqual([await page.locator('#hours [role="checkbox"]').count(), await page.locator('#days [role="checkbox"]').count()], [24, 7])
        await page.mouse.click(...await middle("hours-10"))
        await text("Charge on Monday and Wednesday, 9:00–10:00 and 11:00–12:00.")
        await page.mouse.move(...await middle("hours-20"))
        await page.mouse.down()
        for (const hour of [21, 22, 23]) await page.mouse.move(...await middle(`hours-${hour}`), { steps: 4 })
        await page.mouse.up()
        await text("Charge on Monday and Wednesday, 9:00–10:00, 11:00–12:00 and 20:00–24:00.")
        await slice("Sunday").focus()
        await page.keyboard.press("Space")
        await text("Charge on Monday, Wednesday and Sunday, 9:00–10:00, 11:00–12:00 and 20:00–24:00.")
        assert.equal(await page.evaluate(() => document.activeElement.id), "days-SU")
        await page.mouse.click(...await middle("days-MO"))
        await text("Charge on Wednesday and Sunday, 9:00–10:00, 11:00–12:00 and 20:00–24:00.")
    },
    async "the bottom bar goes through all themes, a card on the Themes page sets its own, and nothing else moves"(page, browser) {
        const button = page.locator("#theme-switcher")
        const card = (theme) => page.locator(`.lcars-cards > [data-lcars-theme="${theme}"]`)
        const color = () => page.evaluate(() => getComputedStyle(document.querySelector(".lcars-frame__top"), "::before").backgroundColor)
        const shows = (theme) => page.waitForFunction((expected) => document.querySelector("#theme").dataset.lcarsTheme === expected
            && document.querySelector("#theme-switcher").textContent === expected
            && [...document.querySelectorAll('.lcars-cards [aria-pressed="true"]')].every((one) => one.id === `select-${expected}`), theme)
        await page.goto(`${BASE}/themes.html`)
        const themes = await page.locator(".lcars-cards > [hx-post]").evaluateAll((cards) => cards.map((card) => card.dataset.lcarsTheme))
        const first = await button.textContent()
        await shows(first)
        // A reload would lose this mark.
        await page.evaluate(() => { window.sameDocument = true })
        const colors = new Set()
        const start = themes.indexOf(first)
        for (const theme of [...themes.slice(start + 1), ...themes.slice(0, start + 1)]) {
            await button.click()
            await shows(theme)
            colors.add(await color())
        }
        // A misspelled theme would show the colors of another one.
        assert.equal(colors.size, themes.length)
        assert.equal(await page.evaluate(() => document.activeElement.id), "theme-switcher")

        const scrolled = () => page.locator(".lcars-layout__content").evaluate((element) => element.scrollTop)
        await card("romulan").getByRole("heading").scrollIntoViewIfNeeded()
        const position = await scrolled()
        assert.ok(position > 500, `the page is scrolled by ${position} only`)
        await card("romulan").getByRole("heading").click()
        await shows("romulan")
        assert.equal(await scrolled(), position)
        assert.equal(await page.locator('.lcars-cards [aria-pressed="true"]').count(), 1)
        await page.getByRole("button", { name: "Select crt-green" }).focus()
        await page.keyboard.press("Enter")
        await shows("crt-green")
        assert.equal(await page.evaluate(() => document.activeElement.id), "select-crt-green")

        // Neither the samples in a card nor an alert choose anything, and the pointer says so.
        const posts = []
        page.on("request", (request) => request.method() === "POST" && posts.push(request.url()))
        await card("vulcan").getByRole("button", { name: "prim", exact: true }).click()
        await card("red-alert").getByRole("heading").click()
        await page.waitForTimeout(300)
        assert.deepEqual(posts, [])
        await shows("crt-green")
        const cursor = (locator) => locator.evaluate((element) => getComputedStyle(element).cursor)
        assert.deepEqual([await cursor(card("vulcan").getByRole("heading")), await cursor(card("vulcan").locator("p")), await cursor(card("red-alert").getByRole("heading"))], ["pointer", "auto", "auto"])

        await button.click()
        await shows("crt-amber")
        assert.equal(posts.length, 1)
        assert.ok(await page.evaluate(() => window.sameDocument), "the page was loaded again")

        // The other pages follow, another client does not.
        const chosen = await color()
        await page.goto(`${BASE}/guide.html`)
        await shows("crt-amber")
        assert.equal(await color(), chosen)
        await button.click()
        await shows("andorian")
        const other = await (await browser.newContext()).newPage()
        await other.goto(`${BASE}/guide.html`)
        assert.equal(await other.locator("#theme-switcher").textContent(), "uss-na")
    },
    async "the points of a timeline have the shapes of buttons, do not overlap, and become a list"(page) {
        const measure = async (width) => {
            await page.setViewportSize({ width, height: 900 })
            await page.goto(`${BASE}/blocks.html`)
            return page.evaluate(() => [...document.querySelectorAll(".lcars-timeline")].map((timeline) => {
                const line = timeline.getBoundingClientRect()
                return [...timeline.querySelectorAll("li")].map((point) => {
                    const box = point.getBoundingClientRect()
                    const parts = [...point.querySelectorAll(".lcars-timeline__marker, .lcars-timeline__label")].map((part) => getComputedStyle(part)).filter((style) => style.display !== "none")
                    const round = (corner) => parts.some((style) => parseFloat(style[corner]) > 0)
                    const middle = (name) => { const part = point.querySelector(name).getBoundingClientRect(); return part.width ? part.x + part.width / 2 : null }
                    return { middles: [middle(".lcars-timeline__marker"), middle(".lcars-timeline__label"), middle(".lcars-timeline__time")], now: point.matches(".lcars-timeline__point--now"), x: box.x, y: box.y, right: box.right, shape: `${round("borderTopLeftRadius") ? "(" : "["}${round("borderTopRightRadius") ? ")" : "]"}`, inside: box.x >= line.x - 1 && box.right <= line.right + 1 }
                })
            }))
        }
        for (const width of [1440, 1100, 768]) {
            const timelines = await measure(width)
            timelines.forEach((points, index) => {
                const onLine = points.filter((point) => !point.now)
                assert.ok(points.every((point) => point.inside), `timeline ${index} leaves its line at ${width}`)
                assert.ok(onLine.every((point, at) => at === 0 || onLine[at - 1].right < point.x), `timeline ${index} overlaps at ${width}`)
            })
            // Texts outside a block are centered on it, but at the ends of the line. As a code the time is the middle of the block.
            const isCode = width > 768
            timelines.forEach((points, index) => points.forEach((point, at) => {
                if (points.length > 1 && (at === 0 || at === points.length - 1)) return
                if (isCode && index === 1) return
                const [marker, ...texts] = point.middles
                const middles = marker === null || (isCode && index === 3) ? texts : [marker, ...texts]
                assert.ok(Math.max(...middles) - Math.min(...middles) < 1, `timeline ${index}, point ${at} is not centered at ${width}: ${middles}`)
            }))
            // The fourth has the end of its last block in a pseudo element at full width.
            for (const index of [0, 1, 2]) assert.deepEqual(timelines[index].map((point) => point.shape), ["(]", "[]", "[]", "[]", "[)"])
            assert.deepEqual(timelines[4].map((point) => point.shape), ["()"])
        }
        for (const points of await measure(390)) {
            assert.ok(points.every((point, at) => point.x === points[0].x && (at === 0 || point.y > points[at - 1].y)))
        }
    },
    async "no slice of a dial covers the focus border of another"(page) {
        for (const path of ["live.html", "forms.html"]) {
            await page.goto(`${BASE}/${path}`)
            const covered = await page.evaluate(() => [...document.querySelectorAll(".lcars-dial__slice")].filter((slice) => {
                slice.scrollIntoView({ block: "center" })
                const matrix = slice.getScreenCTM()
                const length = slice.getTotalLength()
                return Array.from({ length: 40 }, (_, index) => slice.getPointAtLength((index + 0.5) * length / 40).matrixTransform(matrix))
                    .some((point) => document.elementFromPoint(point.x, point.y) !== slice)
            }).map((slice) => slice.id))
            assert.deepEqual(covered, [])
        }
    },
    async "a dial with a single choice releases the last one and refuses what is unavailable"(page) {
        await page.goto(`${BASE}/forms.html`)
        const chosen = () => page.evaluate(() => [
            [...document.querySelectorAll('#heading [aria-checked="true"]')].map((slice) => slice.dataset.lcarsValue).join(),
            [...document.querySelectorAll("#heading input:checked")].map((input) => input.value).join(),
        ])
        assert.deepEqual(await chosen(), ["N", "N"])
        await page.locator("#heading-E").focus()
        await page.keyboard.press("Enter")
        assert.deepEqual(await chosen(), ["E", "E"])
        await page.locator("#heading-S").dispatchEvent("pointerdown", { button: 0 })
        assert.deepEqual(await chosen(), ["E", "E"])
    },
    async "a tooltip opens by pointer and keyboard, and Escape closes it"(page) {
        await page.goto(`${BASE}/feedback.html`)
        const warp = page.locator("#tip-warp")
        const button = page.getByRole("button", { name: "Warp" })
        await button.hover()
        await warp.waitFor()
        const [tip, anchor] = [await warp.boundingBox(), await button.boundingBox()]
        assert.ok(tip.y + tip.height <= anchor.y, "the tooltip is not above its trigger")
        if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/tooltip-desktop.png` })
        await page.mouse.move(tip.x + 20, tip.y + 10, { steps: 5 })
        await page.waitForTimeout(400)
        assert.ok(await warp.isVisible(), "the tooltip closed under the pointer")
        await page.mouse.move(5, 5)
        await warp.waitFor({ state: "hidden" })

        await button.focus()
        await page.keyboard.press("Tab")
        const panel = page.getByRole("dialog", { name: "Impulse drive" })
        await panel.waitFor()
        await panel.getByRole("link").focus()
        await page.waitForTimeout(400)
        assert.ok(await panel.isVisible(), "the panel closed while it held the focus")
        await page.keyboard.press("Escape")
        await panel.waitFor({ state: "hidden" })
        assert.equal(await page.evaluate(() => document.activeElement.dataset.lcarsTooltip), "tip-impulse")
    },
    async "a tooltip is beside its trigger and on the screen, wherever the trigger is"(page) {
        const wrong = []
        for (const width of [320, 390, 1200]) {
            await page.setViewportSize({ width, height: 700 })
            for (const align of ["left", "center", "right"]) for (const scrolled of [false, true]) for (const position of ["top", "bottom", "left", "right"]) {
                await page.goto(`${BASE}/feedback.html`)
                const found = await page.evaluate(async ({ align, scrolled, position }) => {
                    const settled = () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))
                    const trigger = document.querySelector(".lcars-tooltip-trigger")
                    const tip = document.getElementById(trigger.dataset.lcarsTooltip)
                    const place = document.createElement("div")
                    Object.assign(place.style, { textAlign: align, padding: "10rem 0" })
                    place.append(trigger)
                    document.querySelector(".lcars-layout__center")[scrolled ? "append" : "prepend"](place)
                    document.querySelector(".lcars-layout__content").scrollTop = scrolled ? 9999 : 0
                    await settled()
                    tip.className = `lcars-tooltip lcars-tooltip--${position}`
                    tip.showPopover({ source: trigger })
                    await settled()
                    const [a, b] = [tip.getBoundingClientRect(), trigger.getBoundingClientRect()]
                    const [x, y] = [Math.max(a.x - b.right, b.x - a.right), Math.max(a.y - b.bottom, b.y - a.bottom)]
                    const onScreen = a.x >= 0 && a.y >= 0 && a.right <= innerWidth && a.bottom <= innerHeight
                    return onScreen && Math.max(x, y) >= 0 && y < 20 && x < 60 ? null : JSON.stringify({ tip: a, trigger: b })
                }, { align, scrolled, position })
                if (found) wrong.push(`${width} ${align} ${scrolled ? "scrolled" : "top"} ${position}: ${found}`)
            }
        }
        assert.deepEqual(wrong, [])
    },
    async "on a phone a tap opens a tooltip, a tap elsewhere closes it"(page, browser) {
        const phone = await (await browser.newContext(PHONE)).newPage()
        await phone.goto(`${BASE}/feedback.html`)
        await phone.getByText("5.4 kW").tap()
        const tip = phone.locator("#tip-output")
        await tip.waitFor()
        const box = await tip.boundingBox()
        assert.ok(box.x >= 0 && box.x + box.width <= 390 && box.y >= 0 && box.y + box.height <= 844, "the tooltip leaves the screen")
        if (process.env.SHOTS) await phone.screenshot({ path: `${process.env.SHOTS}/tooltip-phone.png` })
        await phone.getByRole("heading", { name: "Spinner" }).tap()
        await tip.waitFor({ state: "hidden" })
    },
    async "typing filters the crew"(page) {
        await page.goto(`${BASE}/live.html`)
        await page.getByLabel("Crew").first().pressSequentially("tom")
        await page.getByText("Tuvok").waitFor({ state: "detached" })
        assert.deepEqual(await page.locator("#crew button").allTextContents(), ["Tom Paris"])
    },
    async "the clock refreshes itself"(page) {
        await page.goto(`${BASE}/live.html`)
        const first = await page.locator("#lcars-clock").textContent()
        await page.waitForFunction((time) => document.querySelector("#lcars-clock").textContent !== time, first, { timeout: 5000 })
        const second = await page.locator("#lcars-clock").textContent()
        await page.waitForFunction((time) => document.querySelector("#lcars-clock").textContent !== time, second, { timeout: 5000 })
    },
    async "the calculator calculates, keeps its log and the focus"(page) {
        await page.goto(`${BASE}/live.html`)
        const display = page.locator(".lcars-calculator__display")
        let formula = ""
        for (const [name, shown] of [["2", "2"], ["plus", "+"], ["3", "3"], ["times", "×"], ["4", "4"]]) {
            formula += shown
            await page.locator(`#lcars-calculator-${name}`).click()
            await page.waitForFunction((expected) => document.querySelector(".lcars-calculator__display").textContent === expected, formula)
        }
        await page.locator("#lcars-calculator-equals").click()
        await page.waitForFunction(() => document.querySelector(".lcars-calculator__display").textContent === "14")
        assert.equal(await page.locator(".lcars-calculator__log li").textContent(), "2+3×4 = 14")
        assert.equal(await page.evaluate(() => document.activeElement.id), "lcars-calculator-equals")
        assert.equal(await display.count(), 1)
        await page.getByRole("button", { name: "2+3×4 = 14" }).click()
        await page.waitForFunction(() => document.querySelector(".lcars-calculator__display").textContent === "2+3×4")
        assert.equal(await page.locator(".lcars-calculator__log li").count(), 1)
        assert.equal(await page.evaluate(() => document.activeElement.id), "lcars-calculator-log-0")
        if (process.env.SHOTS) await page.locator(".lcars-calculator").screenshot({ path: `${process.env.SHOTS}/calculator-desktop.png` })
    },
    async "a guide stands side by side, stacks on a phone, and takes the menu of the frame in landscape"(page) {
        const boxes = async (width, height) => {
            await page.setViewportSize({ width, height })
            await page.goto(`${BASE}/guide.html`)
            return page.evaluate(() => Object.fromEntries(["guide__overview", "guide__details", "guide__content", "guide__list", "frame__top"].map((name) => {
                const box = document.querySelector(`.lcars-${name}`).getBoundingClientRect()
                return [name, { x: box.x, y: box.y, right: box.right, bottom: box.bottom, width: box.width, height: box.height }]
            })))
        }
        const themes = page.getByRole("navigation", { name: "Menu" }).getByRole("link", { name: "Themes" })
        const wide = await boxes(1280, 800)
        assert.ok(wide.guide__overview.right <= wide.guide__details.x && wide.guide__overview.y === wide.guide__details.y)
        assert.equal(await themes.count(), 1)
        const phone = await boxes(390, 844)
        assert.ok(phone.guide__overview.bottom <= phone.guide__details.y)
        assert.ok(Math.abs(phone.guide__details.height / phone.guide__overview.height - 2) < 0.05)
        const landscape = await boxes(844, 390)
        assert.equal(landscape.frame__top.height, 0)
        assert.ok(landscape.guide__content.height > 280, `content is ${landscape.guide__content.height} high`)
        assert.equal(await themes.count(), 1)
        await themes.click()
        await page.waitForURL("**/themes.html")
        // Only the two parts scroll, never the frame around them.
        await boxes(390, 844)
        await page.locator(".lcars-guide__content").evaluate((element) => element.scrollTo(0, 200))
        assert.equal(await page.locator(".lcars-guide__content").evaluate((element) => element.scrollTop), 200)
        assert.equal(await page.locator(".lcars-layout__content").evaluate((element) => element.scrollHeight - element.clientHeight), 0)
    },
    async "on a phone each bar of the frame is one line, and the menu holds the buttons of the bars, too"(page, browser) {
        const heights = (tab) => tab.evaluate(() => [".lcars-frame__top", ".lcars-frame__bottom"].map((bar) => document.querySelector(bar).getBoundingClientRect().height))
        for (const width of [390, 320]) {
            const phone = await (await browser.newContext({ ...PHONE, viewport: { width, height: 844 } })).newPage()
            // The theme with the longest name, because the bottom bar shows it.
            await phone.request.post(`${BASE}/api/theme?name=cardassian`)
            for (const path of ["index", "buttons", "blocks", "forms", "feedback", "text", "live", "themes", "guide"]) {
                await phone.goto(`${BASE}/${path}.html`)
                await phone.evaluate(() => document.fonts.ready)
                assert.deepEqual(await heights(phone), [44, 44], `${path} at ${width}`)
            }
            const analytical = phone.getByRole("link", { name: "Analytical" })
            assert.ok(!(await analytical.isVisible()))
            await phone.getByRole("button", { name: "Menu" }).tap()
            const entries = await phone.locator(".lcars-menu .lcars-button:visible").allTextContents()
            assert.deepEqual(entries, ["Analytical", "Guide", "Slide", "Message", "Chrome", "Buttons", "Blocks", "Forms", "Feedback", "Text", "Live", "Themes"])
            await analytical.tap()
            await phone.waitForURL("**/analytical.html")
        }
        await page.goto(`${BASE}/index.html`)
        assert.equal(await page.getByRole("link", { name: "Analytical" }).count(), 1)
        assert.ok(await page.locator(".lcars-frame__top").getByRole("link", { name: "Analytical" }).isVisible())
    },
    async "on a phone the sidebar is a menu, on a desktop it stands in the frame"(page, browser) {
        await page.goto(`${BASE}/index.html`)
        const live = page.getByRole("link", { name: "Live" })
        assert.ok(await live.isVisible())
        assert.ok(!(await page.getByRole("button", { name: "Menu" }).isVisible()))

        const phone = await (await browser.newContext(PHONE)).newPage()
        await phone.goto(`${BASE}/index.html`)
        const menuEntry = phone.getByRole("link", { name: "Live" })
        assert.ok(!(await menuEntry.isVisible()))
        await phone.getByRole("button", { name: "Menu" }).tap()
        await menuEntry.waitFor()
        if (process.env.SHOTS) await phone.screenshot({ path: `${process.env.SHOTS}/menu-phone.png` })
        await menuEntry.tap()
        await phone.waitForURL("**/live.html")
    },
}

;(async () => {
    const browser = await chromium.launch()
    const results = await Promise.all(Object.entries(steps).map(async ([name, step]) => {
        const page = await (await browser.newContext({ viewport: { width: 1280, height: 900 } })).newPage()
        page.setDefaultTimeout(10000)
        const errors = []
        page.on("pageerror", (error) => errors.push(error.message))
        page.on("console", (message) => message.type() === "error" && !message.location().url.endsWith("favicon.ico") && errors.push(message.text()))
        try {
            await step(page, browser)
            assert.deepEqual(errors, [])
            console.log(`  ok    ${name}`)
            return true
        } catch (error) {
            console.error(`  FAIL  ${name}\n        ${error.message.split("\n").slice(0, 12).join("\n        ")}`)
            return false
        }
    }))
    await browser.close()
    process.exit(results.every(Boolean) ? 0 : 1)
})()
