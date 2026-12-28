// P5-06 Storage Demo: plugin-private key/value storage via the P4 Host API.
// `storageSet` / `storageGet` require the storage.plugin permission.
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";
import { storageSet, storageGet } from "astra";

export default class StorageDemo extends View {
  init() {
    // 首帧即写入并读回插件私有存储（需 storage.plugin 授权）。
    try {
      storageSet("demo-key", { count: 1, note: "from JS" });
      this.value = storageGet("demo-key");
      this.status = "write+read ok";
    } catch (err) {
      this.status = "storage failed: " + err;
    }
  }

  render(cx) {
    return v_flex()
      .size_full()
      .p(16)
      .gap(12)
      .child("Storage Demo")
      .child(this.status)
      .child("stored value: " + JSON.stringify(this.value))
      .child(
        Button.new("write-storage")
          .on_click((_event, event_cx) => {
            try {
              storageSet("demo-key", { count: 1, note: "from JS" });
              this.status = "write ok";
            } catch (err) {
              this.status = "write failed: " + err;
            }
            event_cx.notify();
          })
          .child("Write demo-key"),
      )
      .child(
        Button.new("read-storage")
          .on_click((_event, event_cx) => {
            try {
              this.value = storageGet("demo-key");
              this.status = "read ok";
            } catch (err) {
              this.status = "read failed: " + err;
            }
            event_cx.notify();
          })
          .child("Read demo-key"),
      );
  }
}
