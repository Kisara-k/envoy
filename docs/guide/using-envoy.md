# Using Envoy day to day

[User guide](README.md) > Day to day

Each section is one task. For what a control does, see [the window, view by view](views.md).

## Read the day in a few minutes

1. Open **Today**. Envoy writes the brief at the time set in Settings, as long as it is running;
   closing the window leaves it in the notification area.
2. Read the headline, then **Messages that need you** first: they usually have a deadline.
3. Open a story's title for the original, or **Open the discussion** for the comments.
4. Use **Deadlines this week** in the side column to jump to anything closing soon.

If the brief is missing for today, the heading says so; **Write today's brief** writes it now.

## Teach Envoy what you want

Envoy gets better from two things you control:

- **Your profile** (Settings, What you care about). Be concrete: what you build, the tools you use,
  and what you do not want. One line of "I do not care about..." removes a lot of noise.
- **Your marks**. On any story in Today or Library, use **More like this** and **Less like this**,
  **Save** for later, or **Dismiss**. In Inbox, flag a row to overrule Envoy's verdict. All of these
  are shown to the model as examples the next time it judges.

To see what Envoy set aside and why, open **Library**, choose **Everything**, and look for
**Set aside** with its reason. If something good was set aside, mark it **More like this**.

## Track an opportunity

1. Open **Opportunities**. The soonest deadlines are at the top.
2. Check **Read on its page** next to the deadline. **Not confirmed** means Envoy could not find the
   date on the opportunity's own page; check it yourself.
3. Choose **Interested** to keep it in view, **Applied** once you have, or **Not for me** to clear it.
4. To get more of a kind of opportunity, add a source for it under **Sources** and tick **Lists
   opportunities**.

## Handle messages that need you

1. In **Inbox**, switch on the accounts and WhatsApp you want judged. Only those are sent to the
   model.
2. Keep **Important** selected. Each row says why it needs you.
3. Open a row to read it. For mail, **Open in Gmail** to answer. For WhatsApp, reply in the box
   (read-only mode must be off).
4. If Envoy got one wrong, flag it.

Mail that is not judged is still readable in **Mail**.

## Add a source

1. Open **Sources**, and add the **Suggested sources** if you have not.
2. Under **Add a source**, pick the kind and give the address: an RSS or Atom feed, a page to watch for
   new text (an events or announcements page), or a Hacker News or Devpost search.
3. Choose **Try it** to see what it would bring, then **Add source**.
4. Set how often it is read. A source that fails shows the reason in red; the others carry on.

## Keep it private and in control

- Leave **read-only mode** on until you want Envoy to change mail or send replies.
- An account or WhatsApp that is switched off sends nothing to the model.
- With **OpenRouter or Ollama** pointed at a local Ollama, nothing leaves the computer.
- The limits under **Schedule and limits** bound how much a day can use.
- What is kept where is described in [security.md](../security.md).
