// P0-04 HostModule verification plugin.
// JS calls Rust through the controlled `astra` HostModule (no GPUI/Rust objects).
import { View } from "gpui-kit";
import { v_flex, Button } from "gpui-base";
import { getVersion, log } from "astra";

export default class AstraHostApiPanel extends View {
  init() {
    // JS calling Rust: getVersion() returns a plain string (HostValue::Str).
    this.version = getVersion();
    this.status = "ready";
  }

  render(cx) {
    return v_flex()
      .size_full()
      .items_center()
      .justify_center()
      .gap(12)
      .child(`Astra Host API version: ${this.version}`)
      .child(`Status: ${this.status}`)
      .child(
        Button.new("call-log")
          // Handler takes (event, cx) — never capture render's cx.
          .on_click((_event, event_cx) => {
            // Parameter passing: a JS string crosses to Rust as HostArguments.
            // Return value is plain data ("logged").
            this.status = log("hello from JS plugin");
            event_cx.notify();
          })
          .child("Call astra.log()"),
      )
      .child(
        Button.new("call-bad")
          .on_click((_event, event_cx) => {
            // Invalid parameter: pass a number where a string is required.
            // Rust `arguments.string(0)?` returns HostError -> JS throws, caught
            // here so a plugin error never crashes the host.
            try {
              log(123);
              this.status = "unexpected: bad arg accepted";
            } catch (error) {
              this.status = `rejected invalid arg: ${error.message}`;
            }
            event_cx.notify();
          })
          .child("Call astra.log(123) — invalid"),
      );
  }
}
