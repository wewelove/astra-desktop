// P5-06 Workspace Inspector: inspects Astra Host API + plugin info.
// Uses the `astra` HostModule registered in P4 (getVersion / pluginGetInfo).
// NOTE: astra.workspace.getCurrent() is declared in P4 but its execution body
// is wired in a later UI integration step; this example uses verified APIs only.
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";
import { getVersion, pluginGetInfo } from "astra";

export default class WorkspaceInspector extends View {
  init() {
    // 首帧即调用受控 Host API，验证 JS → Rust 链路（需 plugin.info 授权）。
    try {
      const version = getVersion();
      const info = pluginGetInfo();
      this.info = "API " + JSON.stringify(version) + " | plugin " + JSON.stringify(info);
    } catch (err) {
      this.info = "inspect failed: " + err;
    }
  }

  render(cx) {
    return v_flex()
      .size_full()
      .p(16)
      .gap(12)
      .child("Workspace Inspector")
      .child(this.info)
      .child(
        Button.new("inspect")
          .on_click((_event, event_cx) => {
            try {
              const version = getVersion();
              const info = pluginGetInfo();
              this.info =
                "API " + JSON.stringify(version) + " | plugin " + JSON.stringify(info);
            } catch (err) {
              this.info = "inspect failed: " + err;
            }
            event_cx.notify();
          })
          .child("Inspect"),
      );
  }
}
