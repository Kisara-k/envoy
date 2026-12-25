// Makes the demo pictures and videos in demo/ (git-ignored) from the front end on sample data.
// Run with `pnpm demo`, or `pnpm demo inbox` for the items with "inbox" in their name. Look, pace and
// guidelines are shared by all apps: C:/Dev/Agentic/Tooling/demo-media/README.md.
import { demo } from "../../../Tooling/demo-media/demo.mjs";

const views = (page) => page.getByRole("navigation", { name: "Views" });
const tab = (name) => (page) => views(page).getByRole("button", { name });
const button = (name) => (page) => page.getByRole("button", { name, exact: true }).first();
const group = (name) => (page) => page.getByRole("group", { name });
const heading = (name) => (page) => page.getByRole("heading", { name }).first();
const go = async (page, name) => {
  await tab(name)(page).click();
  await away(page);
  await page.waitForTimeout(700);
};
/** Takes the pointer off everything, so that no tooltip covers the screen. */
const away = (page) => page.mouse.move(2, 2);

/** A story, opportunity or message by words in it, or a control inside it. */
const card = (text, inside) => (page) => {
  const found = page.locator("li.entry, li.story").filter({ hasText: text }).first();
  return inside ? inside(found) : found;
};
const mark = (name) => (at) => at.getByRole("button", { name, exact: true });
const source = (name) => (page) => page.locator("li.source").filter({ hasText: name }).first();
const request = (text) => (page) => page.locator("li.request").filter({ hasText: text }).first();
const section = (title) => (page) =>
  page
    .locator("section")
    .filter({ has: heading(title)(page) })
    .last();
const askBox = (page) => page.getByLabel("Instruction or question for Envoy");

/** Scrolls something into the middle (or to "start") at a pace the eye can follow. */
async function glide(page, at, block = "center") {
  await at(page).evaluate((el, where) => el.scrollIntoView({ behavior: "smooth", block: where }), block);
  await page.waitForTimeout(900);
}
const jump = (page, at, block = "center") =>
  at(page).evaluate((el, where) => el.scrollIntoView({ block: where }), block);

/** Envoy starts in read-only mode; replies need it switched off. */
async function allowReplies(page) {
  await button("Settings")(page).click();
  await page.getByRole("switch", { name: "Read-only mode" }).uncheck();
  await button("Save settings")(page).click();
  await page.getByText("Saved", { exact: true }).waitFor();
  await go(page, "Today");
}

/** The sample mailboxes have other addresses than the sample Inbox; this gives both the same ones. */
async function sameAddresses(page) {
  await page.route("**/core/sample.ts*", async (route) => {
    const response = await route.fetch();
    const body = (await response.text())
      .replaceAll("kd.personal@gmail.com", "ada@example.com")
      .replaceAll("studio.work@gmail.com", "ada.work@example.com")
      .replaceAll("a.very.long.address.for.newsletters@gmail.com", "ada.news@example.com");
    await route.fulfill({ response, body });
  });
  await page.reload();
  await views(page).waitFor();
  await page.waitForTimeout(600);
}

/** Starts every scene on the same Tuesday morning, so the sample's days and times read right. */
function morning() {
  const Real = Date;
  const shift = new Real(2026, 11, 22, 10, 10).getTime() - Real.now();
  window.Date = class extends Real {
    constructor(...args) {
      super(...(args.length ? args : [Real.now() + shift]));
    }
    static now() {
      return Real.now() + shift;
    }
  };
}

/** The sheets show two screens side by side, so theirs are smaller to keep the text readable. */
const SHEET = { width: 1120, height: 720 };

const about =
  "Envoy reads the sources, mail and chats you choose, has a model judge each one against what you care about, and writes one short brief a day. Everything shown here is made-up sample data.";

await demo(
  {
    app: "Envoy",
    about,
    root: new URL("..", import.meta.url),
    web: { port: 1441, ready: (page) => views(page).waitFor(), init: morning },
  },
  async (d) => {
    // Videos

    await d.video(
      "10-morning",
      {
        title: "A morning with Envoy",
        text: "One short brief instead of a dozen feeds and inboxes. Shown on sample data.",
      },
      async (v) => {
        const { page } = v;
        await v.say("This morning, Envoy read your sources and wrote one brief");
        await v.say("The top line sums up the day");
        await v.hover(card("4-bit quantisation", (at) => at.locator(".why")));
        await v.say("Each story says why it was picked for you");
        await v.say("Save the ones to read later");
        await v.click(card("900-line agent harness", mark("Save")));
        await glide(page, heading("Opportunities"), "start");
        await v.say("Next, things you could take part in, with their deadlines");
        await glide(page, heading("Messages that need you"));
        await v.say("Last, the messages that need an answer from you");
        await v.say("The Inbox has all of them, mail and WhatsApp together");
        await v.click(tab("Inbox"));
        await glide(page, card("Priya Raman"), "start");
        await v.click(card("Priya Raman", (at) => at.locator("button.msg-main")));
        await v.say("Priya needs an answer by tonight");
        await v.say("Opportunities keeps the deadlines in order");
        await v.click(tab("Opportunities"));
        await v.say("The nearest one is at the top");
        await v.say("The Assistant answers questions about all of it");
        await v.click(tab("Assistant"));
        await glide(page, request("What did I miss"));
        await v.say("Here it was asked: What did I miss while I was away?");
        await v.say("One look, and you know what needs you today");
      },
    );

    await d.video(
      "11-messages",
      {
        title: "Answer what needs you",
        text: "Mail and WhatsApp in one list, sorted by whether they need you. Sample data; replying is already allowed in Settings.",
        before: async (page) => {
          await allowReplies(page);
          await go(page, "Inbox");
          await jump(page, group("Which messages"), "start");
        },
      },
      async (v) => {
        const { page } = v;
        await v.say("The Inbox shows only the messages that need you");
        await v.hover(card("Priya Raman", (at) => at.locator(".reason")));
        await v.say("Each one has a summary and the reason it matters");
        await v.say("Open a chat to read it");
        await v.click(card("Priya Raman", (at) => at.locator("button.msg-main")));
        await glide(page, (p) => p.getByLabel("Reply", { exact: true }));
        await v.say("Write the reply yourself. Envoy never sends on its own");
        await v.fill(
          (p) => p.getByLabel("Reply", { exact: true }),
          "Yes, I can take the 9:00 slot. Good luck!",
        );
        await v.click((p) => p.locator("form.reply button"));
        await v.say("It goes out from your own WhatsApp account");
        await v.click(card("Priya Raman", (at) => at.locator("button.msg-main")));
        await v.say("Mail opens the same way");
        await glide(page, card("Can you confirm"));
        await v.click(card("Can you confirm", (at) => at.locator("button.msg-main")));
        await glide(page, button("Open in Gmail"));
        await v.hover(button("Open in Gmail"));
        await v.say("Answer mail in Gmail, one click away");
        await glide(page, group("Which messages"), "start");
        await v.say("Everything also lists what Envoy left out, and why");
        await v.click((p) => group("Which messages")(p).getByRole("button", { name: "Everything" }));
        await glide(page, card("Batch of 2024"));
        await v.say("If it got one wrong, flag it. Envoy learns from that");
        await v.click(card("Batch of 2024", (at) => at.locator("button.flag")));
        await v.wait(800);
      },
    );

    await d.video(
      "12-assistant",
      {
        title: "Tell Envoy what to do",
        text: "Ask in plain words, approve the big steps, undo what you do not like. Replies and results here are scripted sample data.",
      },
      async (v) => {
        const { page } = v;
        await v.say("The box at the top is there in every view");
        await v.say("Say what you want in your own words");
        await v.fill(askBox, "Check my sources more often");
        await v.press("Enter");
        await v.say("The Assistant does it and tells you the result");
        await request("Check my sources more often")(page).getByText("Done", { exact: true }).waitFor();
        await v.say("When it is done, it says so");
        await glide(page, request("Clean up the sources"));
        await v.say("Before a big step, such as removing 4 sources, it asks first");
        await v.click((p) => request("Clean up the sources")(p).getByRole("button", { name: "Approve" }));
        await v.say("It goes on only after you approve");
        await request("Clean up the sources")(page).getByText("Done", { exact: true }).waitFor();
        await glide(page, request("Drop the noisy feeds"));
        await v.say("Each request lists what it changed");
        await v.click((p) => request("Drop the noisy feeds")(p).getByRole("button", { name: "2 changes" }));
        await glide(page, request("Drop the noisy feeds"));
        await v.say("Not what you wanted? Undo it");
        await v.click((p) => request("Drop the noisy feeds")(p).getByRole("button", { name: "Undo all" }));
        await v.say("Both sources are switched on again");
      },
    );

    await d.video(
      "13-deadline",
      {
        title: "Follow an opportunity to its deadline",
        text: "Contests, grants and calls that fit you, before they close. Shown on sample data.",
      },
      async (v) => {
        const { page } = v;
        const showcase = "IEEE student branch: call for project";
        await v.say("Today shows which deadlines are close");
        await v.hover((p) => p.locator(".side-row").first());
        await v.say("Click one to see all opportunities");
        await v.click((p) => p.locator(".side-row").first());
        await v.say("The soonest deadline comes first");
        await v.hover(card("Open Agents Challenge", (at) => at.locator(".basis")));
        await v.say("Read on its page: Envoy checked this date at the source");
        await glide(page, card(showcase));
        await v.hover(card(showcase, (at) => at.locator(".basis")));
        await v.say("Not confirmed: check this one yourself first");
        await v.say("Want to take part? Choose Interested");
        await v.click(card(showcase, (at) => at.getByRole("button", { name: "Interested" })));
        await glide(page, group("Which opportunities"));
        await v.click((p) => group("Which opportunities")(p).getByRole("button", { name: /^Interested/ }));
        await v.say("Interested is now your short list");
        await v.say("Once you have entered, choose Applied");
        await v.click(card("Open Agents Challenge", (at) => at.getByRole("button", { name: "Applied" })));
        await v.click((p) => group("Which opportunities")(p).getByRole("button", { name: /^Applied/ }));
        await v.say("It moves to Applied, and off your list of things to do");
      },
    );

    // Step by step

    await d.steps(
      "30-first-setup",
      {
        title: "Set Envoy up for the first time",
        viewport: SHEET,
        text: "Three steps, then the first brief can be written. The models named here are sample data.",
        query: "?empty",
      },
      async (page, step) => {
        const setup = (p) => p.locator(".setup-card").first();
        await step("Today lists what is still missing. Start with Open Models.", {
          at: button("Open Models"),
        });
        await button("Open Models")(page).click();
        await page.getByRole("combobox", { name: "Provider for all three presets" }).click();
        await page.getByRole("option", { name: "Ollama" }).click();
        await page.waitForTimeout(500);
        await page.getByLabel("Model for all three presets").fill("model-large");
        await jump(page, (p) => p.getByRole("region", { name: "First setup" }), "end");
        await step("Choose where the model runs: your Claude plan, OpenRouter, or Ollama on this computer.", {
          at: (p) => p.getByRole("region", { name: "First setup" }),
        });
        await button("Use for all three")(page).click();
        await page.waitForTimeout(600);
        const interests = (p) => p.getByLabel("Your interests");
        await interests(page).fill(
          "Final-year computer science student.\nI care about: local models, agent tooling, desktop automation.\nI do not care about: funding news, crypto.",
        );
        await jump(page, interests);
        await step("In Settings, write what you care about and what you do not. Then save.", {
          at: interests,
        });
        await button("Save settings")(page).click();
        await page.waitForTimeout(600);
        await go(page, "Sources");
        await step("In Sources, add the suggested ones. You can add your own later.", { at: setup });
        await page.getByRole("button", { name: /^Add all/ }).click();
        await page.waitForTimeout(1500);
        await go(page, "Today");
        await step("Everything is ready. Write the first brief now, or wait for the daily one.", {
          at: button("Write today's brief"),
        });
      },
    );

    await d.steps(
      "31-add-source",
      {
        title: "Add a source of your own",
        viewport: SHEET,
        text: "Any feed or web page can go into the brief. The preview titles are sample data.",
        before: async (page) => {
          await go(page, "Sources");
          await jump(page, section("Add a source"));
        },
      },
      async (page, step) => {
        const form = (p) => p.locator("form.add-source");
        const crop = section("Add a source");
        await page.getByRole("combobox", { name: "Kind", exact: true }).click();
        await step("In Sources, go to Add a source and pick the kind.", {
          at: (p) => p.getByRole("listbox", { name: "Kind", exact: true }),
        });
        await page.getByRole("option", { name: "Web page" }).click();
        await page.getByLabel("Page address").fill("https://uni.example/scholarships");
        await page.getByLabel("Name (optional)").fill("Scholarship calls");
        await page.getByLabel("Lists opportunities").check();
        await step(
          "Give the address and a name. Tick Lists opportunities for pages of contests, grants or calls.",
          { at: form },
        );
        await button("Try it")(page).click();
        await page.locator(".trial").waitFor();
        await jump(page, crop);
        await step("Try it shows what the source would bring, before you add it.", {
          at: (p) => p.locator(".trial"),
        });
        await button("Add source")(page).click();
        await page.waitForTimeout(900);
        await jump(page, source("Scholarship calls"));
        await step("Add source puts it in the list. Set how often it is read, or switch it off.", {
          at: source("Scholarship calls"),
        });
      },
    );

    await d.steps(
      "32-find-in-library",
      {
        title: "Find something you saw before",
        viewport: SHEET,
        text: "The Library keeps every story Envoy read, also the ones it left out of the brief. Shown on sample data.",
        before: (page) => go(page, "Library"),
      },
      async (page, step) => {
        const search = (p) => p.getByLabel("Search stories");
        await search(page).fill("model");
        await step("Open the Library and type a word you remember. Press Enter.", { at: search });
        await search(page).press("Enter");
        await page.waitForTimeout(500);
        await page.getByRole("combobox", { name: "Source" }).click();
        await step("Too many results? Choose the source it came from.", {
          at: (p) => p.getByRole("listbox", { name: "Source" }),
        });
        await page.getByRole("option", { name: /Local Inference Letter/ }).click();
        await page.waitForTimeout(600);
        await card("30B model", mark("Save"))(page).click();
        await away(page);
        await step("There it is. Click the title to open the original, or save it to keep it.", {
          at: card("30B model"),
        });
        await button("Clear search")(page).click();
        await page.getByRole("combobox", { name: "Source" }).click();
        await page.getByRole("option", { name: "All sources" }).click();
        await group("Which stories")(page).getByRole("button", { name: "Saved" }).click();
        await step("Saved holds the stories you kept, so next time is quicker.", {
          at: group("Which stories"),
        });
      },
    );

    await d.steps(
      "33-teach",
      {
        title: "Teach Envoy what you like",
        viewport: SHEET,
        text: "Your marks and your own words decide what reaches you tomorrow. Shown on sample data.",
      },
      async (page, step) => {
        await card("900-line agent harness", mark("More like this"))(page).click();
        await card("30B model on one", mark("Less like this"))(page).click();
        await away(page);
        await jump(page, card("900-line agent harness"));
        await step("On any story, choose More like this or Less like this. Envoy uses it as an example.", {
          at: card("900-line agent harness", (at) => at.locator(".marks")),
        });
        await go(page, "Library");
        await group("Which stories")(page).getByRole("button", { name: "Everything" }).click();
        await page.waitForTimeout(500);
        await jump(page, card("head of partnerships"));
        await step("In the Library, Everything also shows what was set aside, and the reason.", {
          at: card("head of partnerships"),
        });
        await button("Settings")(page).click();
        await away(page);
        await page.waitForTimeout(600);
        const interests = (p) => p.getByLabel("Your interests");
        await jump(page, interests);
        await step("In Settings, say what you care about in your own words. This has the most effect.", {
          at: interests,
        });
      },
    );

    await d.steps(
      "34-allow-replies",
      {
        title: "Allow replies and mail changes",
        viewport: SHEET,
        text: "Envoy starts in read-only mode: it changes nothing until you allow it. Shown on sample data.",
        before: (page) => go(page, "Inbox"),
      },
      async (page, step) => {
        const open = async () => {
          await card("Priya Raman", (at) => at.locator("button.msg-main"))(page).click();
          await page.waitForTimeout(600);
          await jump(page, card("Priya Raman"));
        };
        await open();
        await step("In read-only mode you can read a chat, but not answer it.", {
          at: (p) => p.getByText("Read-only mode is on"),
        });
        await button("Settings")(page).click();
        const toggle = (p) => p.locator("label.toggle").filter({ hasText: "Read-only mode" });
        await toggle(page).getByRole("switch").uncheck();
        await away(page);
        await step("Open Settings, switch Read-only mode off, then choose Save settings.", { at: toggle });
        await button("Save settings")(page).click();
        await page.waitForTimeout(500);
        await go(page, "Inbox");
        await open();
        await step("The chat now has a reply box. In Mail you can also star, archive and delete.", {
          at: (p) => p.locator("form.reply"),
        });
      },
    );

    await d.steps(
      "35-link-whatsapp",
      {
        title: "Link WhatsApp",
        viewport: SHEET,
        text: "Optional. Read the warning first: WhatsApp does not allow this and can ban an account for it. The code shown is not a real one.",
        query: "?empty&pairing",
        before: (page) => go(page, "Inbox"),
      },
      async (page, step) => {
        await step("In the Inbox, choose Link WhatsApp.", { at: button("Link WhatsApp") });
        await button("Link WhatsApp")(page).click();
        await page.getByRole("checkbox", { name: "I understand the risk to my account" }).check();
        await step("Read what it means. Tick the box only if you accept the risk.", {
          at: (p) => p.locator(".link-card"),
        });
        await button("Show the code to scan")(page).click();
        await page.getByText("Scan with your phone").waitFor();
        await step("Scan the code with WhatsApp on your phone, under Linked devices.", {
          at: (p) => p.locator(".link-card"),
        });
      },
    );

    // Screens

    await d.picture("50-today", {
      title: "Today: the daily brief",
      text: "What is worth your time today, on one page. Shown on sample data.",
      notes: [
        { at: (p) => p.locator(".headline"), text: "The whole day in one sentence." },
        {
          at: card("4-bit quantisation"),
          side: "left",
          text: "A story in short. The Why line says what makes it matter to you.",
        },
        {
          at: card("900-line agent harness", (at) => at.locator(".marks")),
          text: "Open the discussion, save, ask for more or less like it, or dismiss. Envoy learns from it.",
        },
        {
          at: askBox,
          side: "right",
          text: "Tell Envoy what to do, or ask it something. This box is in every view.",
        },
        { at: section("Deadlines this week"), text: "Opportunities you follow that close within a week." },
        { at: section("Collection"), text: "When your sources were last read, and whether one failed." },
      ],
    });

    await d.picture("51-inbox", {
      title: "Inbox: which messages need you",
      text: "Mail and WhatsApp chats, each judged on whether you have to act. Shown on sample data.",
      viewport: { width: 1440, height: 980 },
      before: (page) => go(page, "Inbox"),
      notes: [
        {
          at: (p) => p.locator(".reading"),
          text: "Choose what Envoy may read. An account that is off is never sent to the model.",
        },
        { at: group("Which messages"), text: "Important hides the rest. Everything shows it too." },
        {
          at: card("Priya Raman"),
          side: "left",
          text: "A summary and the reason it needs you. Click to read all of it.",
        },
        {
          at: card("Amma", (at) => at.locator("button.flag")),
          text: "Wrong? Press the flag to correct it. Envoy learns from that.",
        },
        { at: button("Check now"), text: "Read mail and chats again right away." },
      ],
    });

    await d.picture("52-opportunities", {
      title: "Opportunities: things you could take part in",
      text: "Contests, hackathons, grants and calls that fit you, soonest deadline first. Shown on sample data.",
      before: (page) => go(page, "Opportunities"),
      notes: [
        {
          at: group("Which opportunities"),
          text: "From open to applied. Ones with a passed deadline move to the last tab.",
        },
        {
          at: card("Open Agents Challenge", (at) => at.getByRole("group")),
          text: "Your decision moves it to the right tab.",
        },
        {
          at: card("Open Agents Challenge", (at) => at.locator(".deadline")),
          side: "left",
          text: "Read on its page: Envoy found this date on the organiser's own page.",
        },
        {
          at: card("Open Agents Challenge", (at) => at.locator(".facts")),
          side: "right",
          text: "Who can enter, team size, prize and cost, without opening the page.",
        },
        {
          at: card("IEEE student branch: call", (at) => at.locator(".basis")),
          side: "left",
          text: "Not confirmed: check this date yourself.",
        },
      ],
    });

    await d.picture("53-library", {
      title: "Library: everything Envoy read",
      text: "Search it, or check what was left out of the brief and why. Shown on sample data.",
      before: async (page) => {
        await go(page, "Library");
        await group("Which stories")(page).getByRole("button", { name: "Everything" }).click();
      },
      notes: [
        {
          at: (p) => p.getByLabel("Search stories"),
          text: "Find a story by a word in its title or summary.",
        },
        { at: (p) => p.getByRole("combobox", { name: "Source" }), text: "Show one source only." },
        {
          at: group("Which stories"),
          text: "Relevant is what fits you. Everything also has what was set aside.",
        },
        {
          at: (p) => p.locator("li.story[data-aside=false]").first(),
          side: "left",
          text: "Below each story: where it came from, what kind it is, and how well it fits you out of 10.",
        },
        {
          at: (p) => p.locator("li.story[data-aside=true]").first(),
          side: "right",
          text: "Set aside: kept out of the brief, with the reason.",
        },
      ],
    });

    await d.picture("54-mail", {
      title: "Mail: all your Gmail accounts in one window",
      text: "For reading and tidying mail. It works even if Envoy judges none of it. Shown on sample data with read-only mode off.",
      before: async (page) => {
        await sameAddresses(page);
        await allowReplies(page);
        await go(page, "Mail");
        await page
          .locator("ol.rows > li")
          .filter({ hasText: "Invoice" })
          .first()
          .locator("button.row-main")
          .click();
        await away(page);
        await page.waitForTimeout(500);
      },
      notes: [
        {
          at: (p) => p.getByRole("button", { name: /ada\.work@example\.com/ }).first(),
          text: "One account, or all of them together.",
        },
        {
          at: (p) => p.locator("ol.rows > li").first(),
          side: "left",
          text: "Unread conversations have a dot.",
        },
        {
          at: (p) => p.getByLabel("Search mail"),
          side: "right",
          text: "Search with Gmail's own words, such as from:ada.",
        },
        {
          at: (p) => p.locator(".reader-tools"),
          text: "Archive, move to the bin, mark as read or star. Hidden in read-only mode.",
        },
        {
          at: (p) => p.locator("ol.messages"),
          text: "The conversation. To answer, use Gmail: Envoy cannot send mail.",
        },
        { at: button("Accounts"), text: "Add or remove a Gmail account." },
      ],
    });

    await d.picture("55-sources", {
      title: "Sources: where Envoy looks",
      text: "Feeds, sites, web pages, mail and chats. Each is read on its own schedule. Shown on sample data.",
      before: (page) => go(page, "Sources"),
      notes: [
        {
          at: (p) => p.locator(".setup-card").first(),
          side: "right",
          text: "Good ones to start with, added in one click.",
        },
        {
          at: (p) => source("Hacker News front page")(p).getByRole("switch"),
          side: "left",
          text: "Switch a source off without losing it.",
        },
        {
          at: source("Local Inference Letter"),
          side: "left",
          text: "Noisy: most of its stories were not worth showing you.",
        },
        { at: source("r/LocalLLaMA"), side: "left", text: "A source that fails says why. The others go on." },
        { at: (p) => source("Meridian")(p).getByRole("combobox"), text: "How often it is read." },
        {
          at: (p) => source("Research accounts")(p).locator(".stories-count"),
          text: "How many stories it has brought.",
        },
      ],
    });

    await d.picture("56-assistant", {
      title: "Assistant: what you asked for, and what it did",
      text: "Every request, its result, and Undo for its changes. Requests and answers here are scripted sample data.",
      viewport: { width: 1440, height: 1240 },
      before: (page) => go(page, "Assistant"),
      notes: [
        {
          at: (p) => p.locator("form.ask"),
          side: "left",
          text: "Type a request or a question here, in any view.",
        },
        {
          at: (p) => p.locator(".ask-state"),
          side: "right",
          text: "Shows when a request is waiting for you.",
        },
        {
          at: group("Show"),
          side: "right",
          text: "Changes lists every change, also your own, and says what Undo brings back.",
        },
        { at: request("Judge today's new stories"), side: "left", text: "How far a running request is." },
        { at: request("Clean up the sources"), side: "right", text: "Big steps wait for your approval." },
        {
          at: (p) => request("Follow the events page")(p).locator(".ask-owner"),
          side: "left",
          text: "If something is unclear, it asks.",
        },
      ],
    });

    await d.picture("57-changes", {
      title: "Changes: see and undo what was done",
      text: "A record of every change, made by you or by the Assistant. Shown on sample data.",
      before: async (page) => {
        await go(page, "Assistant");
        await button("Changes")(page).click();
        await page.waitForTimeout(500);
        await page.getByRole("button", { name: "Details of: Changed settings: brief time" }).click();
      },
      notes: [
        {
          at: (p) => p.locator("li.change-group").nth(1),
          side: "left",
          text: "Changes from one request stay together and can be undone together.",
        },
        {
          at: (p) => p.locator("li.change").first().getByRole("button", { name: /^Undo/ }),
          side: "right",
          text: "Undo a single change.",
        },
        {
          at: (p) => p.locator(".change-detail").first(),
          side: "right",
          text: "What it was before, and what it became.",
        },
        {
          at: (p) => p.locator("li.change input[type=checkbox]").nth(5),
          side: "left",
          text: "Tick several to undo them in one go.",
        },
        {
          at: (p) => p.locator("li.change").filter({ hasText: "Startup Funding Daily" }),
          side: "right",
          text: "If something cannot come back, the change says so.",
        },
      ],
    });
  },
);
