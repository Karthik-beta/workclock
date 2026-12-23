# workclock for Java

A Java binding of the workclock [C ABI](../spec/contract-v1.md) for JDK 25 or
later on 64-bit platforms, using the Foreign Function and Memory API. It has no
runtime dependency and is not published to Maven Central. Build the native
library from the repository root:

```sh
cargo build -p workclock-ffi --locked --release
javac -d java/out $(find java/src/main -name '*.java')
```

The library is loaded from `java.library.path`. Run your application with
`-Djava.library.path=target/release --enable-native-access=ALL-UNNAMED`.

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
recurring holiday group. Errors are unchecked subclasses of
`WorkclockException`, one for each ABI error code. A `Schedule` can be shared
between threads.

`between` truncates toward zero to whole seconds. `add` and `sub` accept whole
seconds only and throw `IllegalArgumentException` otherwise.

## Test

The test program reads pairs of conformance stream and transcript paths.

```sh
cargo build -p workclock-ffi --locked
python3 tests/fixtures/conformance.py flatten target/conformance
javac -d java/out $(find java/src -name '*.java')
java --enable-native-access=ALL-UNNAMED -Djava.library.path=target/debug \
  -cp java/out io.github.karthikbeta.workclock.WorkclockTest \
  target/conformance/workclock-conformance.jsonl target/conformance/java.jsonl
python3 tests/fixtures/conformance.py check \
  target/conformance/workclock-conformance.jsonl target/conformance/java.jsonl
```
