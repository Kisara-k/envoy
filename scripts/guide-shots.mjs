// Captures the screenshots for docs/guide from the front end on sample data.
// Run with `pnpm guide:shots`. It starts its own Vite server, drives the installed Microsoft Edge
// through Playwright, and writes PNGs to docs/guide/images (git-ignored).
import { mkdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { createServer } from "vite";
import { chromium } from "playwright-core";

const root = fileURLToPath(new URL("..", import.meta.url));
const out = fileURLToPath(new URL("../docs/guide/images/", import.meta.url));

const server = await createServer({
  root,
  logLevel: "warn",
  server: { port: 1441, strictPort: false },
});
await server.listen();
const base = server.resolvedUrls.local[0];

const browser = await chromium.launch({ channel: "msedge" });
const context = await browser.newContext({
  viewport: { width: 1440, height: 900 },
  deviceScaleFactor: 1,
  colorScheme: "dark",
  reducedMotion: "reduce",
});

const page = await context.newPage();

async function open(query = "") {
  await page.goto(base + query);
  await page.getByRole("navigation", { name: "Views" }).waitFor();
  await page.waitForLoadState("networkidle");
  await settle();
}

async function view(name) {
  await page.getByRole("navigation", { name: "Views" }).getByRole("button", { name }).click();
  await settle();
}

async function settle() {
  // The sample backend answers after about 150 ms.
  await page.waitForTimeout(600);
}

async function shot(name) {
  await page.screenshot({ path: out + name + ".png" });
  console.log("wrote", name + ".png");
}

// The views scroll inside the window, not the document, so a full-page screenshot would stop at
// the window's height. Grow the window to the tallest scrolling area for one shot instead.
async function tall(name) {
  const height = await page.evaluate(() =>
    Math.max(
      ...[...document.querySelectorAll("*")]
        .filter((e) => /auto|scroll/.test(getComputedStyle(e).overflowY))
        .map((e) => e.scrollHeight - e.clientHeight + window.innerHeight),
      window.innerHeight,
    ),
  );
  await page.setViewportSize({ width: 1440, height: Math.min(height + 24, 6000) });
  await settle();
  await shot(name);
  await page.setViewportSize({ width: 1440, height: 900 });
}

try {
  await mkdir(out, { recursive: true });

  await open("?empty");
  await shot("01-first-run");

  await open();
  await shot("02-today");

  await view("Inbox");
  await shot("03-inbox");
  const chat = page.locator("button.msg-main").filter({ hasText: "WhatsApp" }).first();
  if (await chat.count()) {
    await chat.click();
    await settle();
    await shot("04-inbox-chat");
  }

  await view("Opportunities");
  await shot("05-opportunities");

  await view("Library");
  await shot("06-library");

  await view("Mail");
  await page.locator("ol.rows > li").first().click();
  await settle();
  await shot("07-mail");

  await page.getByRole("button", { name: "Accounts", exact: true }).click();
  await settle();
  await shot("08-accounts");
  await page.keyboard.press("Escape");

  await view("Sources");
  await tall("09-sources");

  await page.getByRole("button", { name: "Settings" }).click();
  await settle();
  await tall("10-settings");

  await open("?empty&pairing");
  await view("Inbox");
  await page.getByRole("button", { name: "Link WhatsApp" }).click();
  await settle();
  await shot("11-whatsapp-warning");
  await page.getByRole("checkbox", { name: "I understand the risk to my account" }).check();
  await page.getByRole("button", { name: "Show the code to scan" }).click();
  await page.getByText("Scan with your phone").waitFor();
  await settle();
  await shot("12-whatsapp-code");
} finally {
  await browser.close();
  await server.close();
}
