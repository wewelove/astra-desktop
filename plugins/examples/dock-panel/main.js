// P0-05 Dock Panel verification plugin.
// A JS plugin contributes a visible Dock panel via gpui-base's DockArea, then
// unloads it through DockArea.remove_panel(id).
//
// All APIs confirmed from gpui-shell 1.0.0 source + website/shell/dock.md:
//   - DockArea.new / register_panel / add_panel / panels / remove_panel (typings.rs)
//   - dock_area(...).tab_bar((group, cx) => ...) (dock.md:162-194)
//
// NOTE: the tab bar deliberately has NO × close button. base refuses to close
// the last (or only) panel of a dock's group (tab_group.rs:237-243, 1582-1608),
// so a single-panel dock cannot be closed via `close_panel`. Unload is verified
// through the explicit `remove_panel(id)` API instead, which has no such gate.
import { View, div } from "gpui-kit";
import { DockArea, dock_area, h_flex, v_flex, Button } from "gpui-base";

// A panel is an ordinary View held by the dock.
class HelloPanel extends View {
  render(cx) {
    return v_flex()
      .size_full()
      .p(16)
      .gap(8)
      .bg(cx.theme().colors.background)
      .child("Hello Dock Panel (contributed by JS plugin)")
      .child(
        div()
          .text_color(cx.theme().colors.foreground)
          .child("This panel lives in the left dock."),
      );
  }
}

export default class DockWorkspace extends View {
  init(_props, cx) {
    // Register the class so a saved layout can rebuild it (dock.md:110).
    DockArea.register_panel("hello-panel", HelloPanel);
    // DockArea is retained state; created once in init, never in render (dock.md:47).
    this.dock = DockArea.new("astra-p0-dock", { version: 1 });
    this.status = "panel present";
    // Edits are queued and applied when this call returns (dock.md:60).
    this.dock.add_panel(cx.new(HelloPanel), {
      name: "hello-panel",
      placement: "left",
      size: 240,
      closable: true,
      zoomable: true,
    });
  }

  render(cx) {
    return v_flex()
      .size_full()
      // Observable feedback for unload. Uses the P0-03-verified pattern:
      // the render() cx is stale inside a handler, so use event_cx.
      .child(
        v_flex()
          .p(8)
          .gap(6)
          .child("Status: " + this.status)
          .child(
            Button.new("unload")
              .on_click((_event, event_cx) => {
                const panels = this.dock.panels();
                if (panels.length > 0) {
                  this.dock.remove_panel(panels[0].id);
                  this.status = "panel unloaded (remove_panel called)";
                } else {
                  this.status = "no panels left";
                }
                event_cx.notify();
              })
              .child("Unload dock panel (remove_panel)"),
          ),
      )
      // Base draws no chrome; the tab bar is drawn entirely by JS.
      // tab_bar handler takes (group, cx); dockTab-equivalent is inlined per tab.
      .child(
        dock_area(this.dock)
          .flex_1()
          .tab_bar((group, cx) =>
            h_flex()
              .h(30)
              .bg(cx.theme().colors.secondary)
              .children(
                group.tabs
                  .filter((tab) => tab.visible)
                  .map((tab) =>
                    h_flex()
                      .id("tab-" + tab.id)
                      .px(10)
                      .items_center()
                      .bg(
                        tab.active
                          ? cx.theme().colors.background
                          : cx.theme().colors.secondary,
                      )
                      .text_color(
                        tab.active
                          ? cx.theme().colors.foreground
                          : cx.theme().colors.muted_foreground,
                      )
                      .select_tab(group, tab.index)
                      .drag_tab(group, tab.index)
                      .child(tab.name),
                  ),
              ),
          ),
      );
  }
}
