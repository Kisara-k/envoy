# Envoy user guide

Envoy reads the sources you choose, has a model judge every story against what you said you care
about, and writes one short brief a day. This guide shows each part of the window and how to get the
most out of it. Installing Envoy, choosing a model and connecting Gmail are covered in the
[project README](../../README.md#quick-start).

| Page | Read it when |
|---|---|
| [The window, view by view](views.md) | You want to know what a view is for and what each control does |
| [Using Envoy day to day](using-envoy.md) | You want to get a task done: read the brief, teach Envoy, track an opportunity, handle messages |

## Envoy at a glance

![Today's brief with deadlines and collection state beside it](images/02-today.png)

The bar along the top holds every view. Settings is the cog at the right.

| View | What it is for |
|---|---|
| **Today** | The daily brief: what is worth knowing, opportunities, messages that need you |
| **Inbox** | Mail and WhatsApp chats with Envoy's verdict on whether each needs you |
| **Opportunities** | Contests, hackathons, grants and calls, with deadlines and your decision on each |
| **Library** | Every story Envoy collected, searchable, with how it was judged |
| **Mail** | A full mail window for your Gmail accounts |
| **Sources** | Where Envoy looks and how often |
| **Settings** | What you care about, the model, schedule and limits, safety, keys |

Envoy starts in **read-only mode**: it reads your mail and chats but changes nothing and sends
nothing until you turn that off in Settings.

## About the screenshots

The pictures show Envoy with made-up sample data, not real accounts. They are generated rather
than kept in the repository, so a fresh copy of the project has none until you run:

```powershell
pnpm install
pnpm guide:shots
```

That starts the window on sample data, opens it in Microsoft Edge, and writes the pictures to
`docs/guide/images/`. Run it again after the window changes. The text of the guide does not depend on
the pictures.
