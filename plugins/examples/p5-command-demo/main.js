// P5-06 Command Demo: calls a registered Astra command through the P4 Host API.
// `commandExecute(name, args)` requires the command.execute permission.
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";
import { commandExecute } from "astra";

export default class CommandDemo extends View {
  init() {
    // 首帧即执行受控命令（需 command.execute 授权）。
    try {
      const out = commandExecute("demo.noop", { value: 42 });
      this.result = "result: " + JSON.stringify(out);
    } catch (err) {
      this.result = "command failed: " + err;
    }
  }

  render(cx) {
    return v_flex()
      .size_full()
      .p(16)
      .gap(12)
      .child("Command Demo")
      .child(this.result)
      .child(
        Button.new("run-command")
          .on_click((_event, event_cx) => {
            try {
              const out = commandExecute("demo.noop", { value: 42 });
              this.result = "result: " + JSON.stringify(out);
            } catch (err) {
              this.result = "command failed: " + err;
            }
            event_cx.notify();
          })
          .child("Execute demo.noop"),
      );
  }
}
