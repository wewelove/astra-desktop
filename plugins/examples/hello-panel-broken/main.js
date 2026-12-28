// Deliberately broken plugin for P0-03 error-isolation verification.
// A syntax/missing-export failure must render a selectable failure surface
// instead of panicking the host process (verified from plugin.rs:1478 `load`).
// This file intentionally has no valid default export.
export default "this is not a View class";
