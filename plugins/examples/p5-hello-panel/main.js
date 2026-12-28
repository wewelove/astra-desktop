// P5-06 Hello Panel: a Shell UI plugin contributing a Dock panel.
// Based on P0-03 verified View + Button + event_cx pattern.
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";

export default class P5HelloPanel extends View {
  init() {
    this.clicks = 0;
  }

  render(cx) {
    return v_flex()
      .size_full()
      .p(16)
      .gap(12)
      .child("P5 Hello Panel — clicks: " + this.clicks)
      .child(
        Button.new("p5-hello-click")
          .on_click((_event, event_cx) => {
            this.clicks += 1;
            event_cx.notify();
          })
          .child("Click me"),
      );
  }
}
