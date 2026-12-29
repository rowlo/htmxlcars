// Shoots every page of the rendered gallery at every supported viewport and checks what a picture does not say.
//
// Runs inside the Playwright container, see tools/screenshot-gallery.sh. Every request is answered from the mounted
// gallery folder, so no server and no network are involved.
//
// Fails on: a page wider than its viewport, a missing file, an error in the console, a touch target below 24 px on a phone,
// text with less contrast than WCAG AA asks for.

const fs = require("fs")
const path = require("path")
const { chromium } = require("playwright")

const GALLERY = process.env.GALLERY || "/gallery"
const SHOTS = process.env.SHOTS || "/shots"
const BASE = "http://gallery.local"
const CONTENT_TYPES = {
    ".html": "text/html; charset=utf-8", ".css": "text/css; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".ttf": "font/ttf",
}
const VIEWPORTS = [
    { name: "desktop", width: 1440, height: 900 },
    { name: "tablet", width: 768, height: 1024 },
    { name: "tablet-small", width: 640, height: 900 },
    { name: "phone", width: 390, height: 844, hasTouch: true, isMobile: true },
    { name: "phone-landscape", width: 844, height: 390, hasTouch: true, isMobile: true },
    { name: "phone-small", width: 320, height: 568, hasTouch: true, isMobile: true },
]

const only = process.argv.slice(2)
const pages = fs.readdirSync(GALLERY).filter((file) => file.endsWith(".html"))
    .map((file) => file.replace(".html", "")).filter((name) => only.length === 0 || only.includes(name))
const problems = pages.length === 0 ? ["no page to shoot: did renderGallery run?"] : []

async function fulfillFromDisk(route) {
    const file = path.join(GALLERY, decodeURIComponent(new URL(route.request().url()).pathname))
    if (!file.startsWith(GALLERY) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
        // The live page polls endpoints that only the served gallery has.
        if (!file.includes("/api/") && !file.endsWith("favicon.ico")) problems.push(`missing file ${file}`)
        await route.fulfill({ status: 204 })
        return
    }
    await route.fulfill({ status: 200, body: fs.readFileSync(file), contentType: CONTENT_TYPES[path.extname(file)] || "application/octet-stream" })
}

/** Runs in the page: everything that is wrong with it, as text. */
function inspect({ touch }) {
    const found = []
    const describe = (element) => `<${element.tagName.toLowerCase()} class="${element.className}"> "${(element.textContent || "").trim().slice(0, 30)}"`
    const isVisible = (element) => element.checkVisibility({ opacityProperty: true, visibilityProperty: true })

    const excess = document.documentElement.scrollWidth - document.documentElement.clientWidth
    if (excess > 0) {
        found.push(`page is ${excess} px wider than the viewport`)
    }
    const main = document.querySelector(".lcars-layout__content")
    if (main && main.scrollWidth > main.clientWidth + 1) {
        found.push(`content is ${main.scrollWidth - main.clientWidth} px wider than its column`)
    }

    if (touch) {
        for (const element of document.querySelectorAll("button, a[class], input, select, textarea")) {
            const box = element.getBoundingClientRect()
            // WCAG 2.5.8 exempts a link inside a sentence.
            if (isVisible(element) && !element.matches("p a") && !element.closest("[data-lcars-size]") && box.height < 24) {
                found.push(`touch target ${Math.round(box.height)} px high: ${describe(element)}`)
            }
        }
    }

    const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true })
    const toRgb = (color) => {
        canvas.clearRect(0, 0, 1, 1)
        canvas.fillStyle = color
        canvas.fillRect(0, 0, 1, 1)
        return [...canvas.getImageData(0, 0, 1, 1).data]
    }
    const luminance = (rgb) => {
        const [red, green, blue] = rgb.slice(0, 3).map((channel) => {
            const value = channel / 255
            return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
        })
        return 0.2126 * red + 0.7152 * green + 0.0722 * blue
    }
    const backgroundOf = (element) => {
        for (let current = element; current; current = current.parentElement) {
            const color = toRgb(getComputedStyle(current).backgroundColor)
            if (color[3] === 255) return color
        }
        return [0, 0, 0, 255]
    }
    const seen = new Set()
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT)
    while (walker.nextNode()) {
        const element = walker.currentNode.parentElement
        if (!walker.currentNode.textContent.trim() || !isVisible(element) || element.closest(":disabled, [aria-disabled=true], script, option")) continue
        if (element.closest("label")?.querySelector(":disabled")) continue
        const style = getComputedStyle(element)
        const [text, background] = [luminance(toRgb(style.color)), luminance(backgroundOf(element))]
        const contrast = (Math.max(text, background) + 0.05) / (Math.min(text, background) + 0.05)
        const required = parseFloat(style.fontSize) >= 24 ? 3 : 4.5
        const message = `contrast ${contrast.toFixed(2)} below ${required}: ${describe(element)}`
        if (contrast < required && !seen.has(message)) {
            seen.add(message)
            found.push(message)
        }
    }
    return found
}

async function shoot(browser, name, viewport) {
    const { name: viewportName, width, height, ...device } = viewport
    const context = await browser.newContext({ viewport: { width, height }, reducedMotion: "reduce", ...device })
    const tab = await context.newPage()
    const label = `${name}-${viewportName}`
    tab.on("console", (message) => message.type() === "error" && problems.push(`${label}: console: ${message.text()}`))
    tab.on("pageerror", (error) => problems.push(`${label}: script: ${error.message}`))
    await tab.route("**/*", fulfillFromDisk)
    await tab.goto(`${BASE}/${name}.html`)
    await tab.evaluate(() => document.fonts.ready)
    await tab.screenshot({ path: `${SHOTS}/${label}.png` })

    problems.push(...(await tab.evaluate(inspect, { touch: Boolean(device.hasTouch) })).map((problem) => `${label}: ${problem}`))

    // A fixed frame scrolls its content inside itself. For the picture of the whole page it grows to the length of the content.
    await tab.addStyleTag({ content: ".lcars-layout--fixed { block-size: auto !important; }" })
    await tab.screenshot({ path: `${SHOTS}/${label}-full.png`, fullPage: true })
    await context.close()
}

(async () => {
    const browser = await chromium.launch()
    const jobs = pages.flatMap((name) => VIEWPORTS.map((viewport) => () => shoot(browser, name, viewport)))
    await Promise.all(Array.from({ length: 4 }, async () => {
        for (let job = jobs.shift(); job; job = jobs.shift()) await job()
    }))
    await browser.close()
    console.log(`${pages.length} pages at ${VIEWPORTS.length} viewports`)
    if (problems.length > 0) {
        console.error(`\n${problems.length} problem(s):\n  ${problems.sort().join("\n  ")}`)
        process.exit(1)
    }
})()
