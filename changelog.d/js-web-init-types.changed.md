- JavaScript: **breaking for TypeScript.** `init` and `initSync` of
  `workclock/web` are typed to take only an options object and to return
  nothing, and the `InitOutput` type is gone. Write
  `init({ module_or_path: url })` for `init(url)`, and
  `initSync({ module: bytes })` for `initSync(bytes)`.
