# workclock for Java

A Java binding of the workclock [C ABI](../spec/contract-v1.md) for JDK 25 or
later on 64-bit platforms, using the Foreign Function and Memory API. It has no
runtime dependency. It is on Maven Central from version 0.6.0:

```xml
<dependency>
  <groupId>io.github.karthik-beta</groupId>
  <artifactId>workclock</artifactId>
  <version>0.6.0</version>
</dependency>
```

The jar carries the native library for `linux-x64`, `linux-arm64` (glibc 2.35 or
later), `osx-arm64` and `win-x64` (needs the Visual C++ runtime). Run your
application with `--enable-native-access=ALL-UNNAMED`, or, on the module path, with
`--enable-native-access=io.github.karthikbeta.workclock`. The library is extracted
to a new directory under `java.io.tmpdir`, which must allow loading it; on
Windows the copy stays there after exit.

`-Dworkclock.library=<file>` loads that file instead. `java.library.path` is not
searched, because on Windows it includes the current directory. On other
platforms, or when you compile the sources yourself, build the library from the
repository root and name it, such as
`-Dworkclock.library=target/release/libworkclock_ffi.so`:

```sh
cargo build -p workclock-ffi --locked --release
javac -d java/out $(find java/src/main -name '*.java')
```

```java
try (var schedule = Schedule.fromJson("""
        {"spec":1,"schedule":{"type":"rules","zone":"Europe/London","workdays":[
          {"start":"09:00","end":"17:00","days":["mon","tue","wed","thu","fri"]}]}}
        """)) {
    var due = schedule.add(Instant.now(), Duration.ofHours(4));
}
```

Schedules are built from [schedule format v1](../spec/schedule-v1.md)
documents, including combined schedules. `HolidayRules.expand` takes one
recurring holiday group, whose `years` is an inclusive `[first, last]` pair and
not a list of years. Errors are unchecked subclasses of
`WorkclockException`, one for each ABI error code. A `Schedule` can be shared
between threads.

Instants and `Duration`s keep their nanoseconds. An instant outside
`-009999-01-02T01:59:59Z` to `9999-12-30T22:00:00.999999999Z` throws
`WorkclockException.OutOfRange`.

## Test

The test program reads pairs of conformance stream and transcript paths.

```sh
cargo build -p workclock-ffi --locked
python3 tests/fixtures/conformance.py flatten target/conformance
javac -d java/out $(find java/src -name '*.java')
java --enable-native-access=ALL-UNNAMED -Dworkclock.library=target/debug/libworkclock_ffi.so \
  -cp java/out io.github.karthikbeta.workclock.WorkclockTest \
  target/conformance/workclock-conformance.jsonl target/conformance/java.jsonl
python3 tests/fixtures/conformance.py check \
  target/conformance/workclock-conformance.jsonl target/conformance/java.jsonl
```

## Package

`java/package.sh` builds the jar, the sources and javadoc jars and the pom with
the JDK. It takes the native libraries from the archives that
`.github/workflows/c-package.yml` builds and never compiles them. Unpack all four
into one directory:

```sh
bash java/package.sh /path/to/archives java/out/package
```

The version in `java/pom.xml` must match the workspace version in `Cargo.toml`.
CI runs the same tests against the packed jar on all four platforms.
