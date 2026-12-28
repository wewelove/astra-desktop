// P0-03 Hello Panel plugin: a minimal GPUI Shell script plugin.
// `main.js` must default-export a class extending View (verified from getting-started.md).
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";

export default class HelloPanel extends View {
  init() {
    this.clicks = 0;
  }

  render(cx) {
    return v_flex()
      .size_full()
      .items_center()
      .justify_center()
      .gap(12)
      .child(`Astra Shell: clicked ${this.clicks} times`)
      .child(
        Button.new("click")
          // Per gpui-shell 1.0.0 docs: a handler takes (event, cx). The `cx`
          // captured by render() belongs to that call only and is stale here.
          .on_click((_event, event_cx) => {
            this.clicks += 1;
            event_cx.notify();
          })
          .child("Click me"),
      );
  }
}
