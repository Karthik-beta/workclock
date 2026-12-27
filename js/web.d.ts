// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

// The generated declarations of `init` and `initSync` also have deprecated
// forms and return the module's raw exports, which change with every build.
export * from "./bundler.js";

/** Where `init` loads the WebAssembly module from. */
export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

/** A compiled WebAssembly module, or its bytes. */
export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Loads the WebAssembly module. Call it once, and wait for it, before using
 * anything else.
 *
 * @param options Where to load the module from; defaults to
 * `workclock_bg.wasm` in the package's `pkg/web/` directory.
 */
export default function init(options?: {
  module_or_path: InitInput | Promise<InitInput>;
}): Promise<void>;

/** Instantiates a WebAssembly module that is already at hand. */
export function initSync(options: { module: SyncInitInput }): void;
