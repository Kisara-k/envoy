// An open dialog covers the page, and with it the tooltips the kit puts at the end of the body. While a
// dialog is open each new one is lifted above it.
export function liftTips(): () => void {
  const watcher = new MutationObserver((records) => {
    for (const node of records.flatMap((r) => [...r.addedNodes])) {
      if (!(node instanceof HTMLElement) || !node.matches(".anchored-tooltip")) continue;
      node.popover = "manual";
      node.showPopover();
    }
  });
  watcher.observe(document.body, { childList: true });
  return () => watcher.disconnect();
}
