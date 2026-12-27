// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

package io.github.karthikbeta.workclock;

import java.io.IOException;
import java.io.UncheckedIOException;
import java.lang.foreign.Arena;
import java.lang.foreign.FunctionDescriptor;
import java.lang.foreign.Linker;
import java.lang.foreign.MemorySegment;
import java.lang.foreign.SymbolLookup;
import java.lang.foreign.ValueLayout;
import java.lang.invoke.MethodHandle;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Map;

/** The C ABI. {@code size_t} is passed as a long, so only 64-bit platforms are supported. */
final class Native {
    private static final MethodHandle SCHEDULE_NEW;
    private static final MethodHandle CALL;
    private static final MethodHandle SCHEDULE_FREE;
    private static final MethodHandle BUFFER_FREE;

    static {
        load();
        var pointer = ValueLayout.ADDRESS;
        var size = ValueLayout.JAVA_LONG;
        var abiVersion = handle("workclock_abi_version", FunctionDescriptor.of(ValueLayout.JAVA_INT));
        try {
            int version = (int) abiVersion.invokeExact();
            if (version != 1) {
                throw new IllegalStateException("workclock_ffi has ABI version " + version + "; expected 1");
            }
        } catch (Throwable error) {
            throw unchecked(error);
        }
        SCHEDULE_NEW = handle("workclock_schedule_new", FunctionDescriptor.of(pointer, pointer, size, pointer));
        CALL = handle("workclock_call", FunctionDescriptor.of(pointer, pointer, pointer, size));
        SCHEDULE_FREE = handle("workclock_schedule_free", FunctionDescriptor.ofVoid(pointer));
        BUFFER_FREE = handle("workclock_buffer_free", FunctionDescriptor.ofVoid(pointer));
    }

    private Native() {
    }

    // java.library.path is not searched: on Windows it holds the current directory by default,
    // so a planted DLL would be loaded.
    private static void load() {
        var override = System.getProperty("workclock.library");
        if (override != null) {
            System.load(Path.of(override).toAbsolutePath().toString());
            return;
        }

        var file = System.mapLibraryName("workclock_ffi");
        var os = System.getProperty("os.name");
        var arch = System.getProperty("os.arch");
        var platform = switch ((os.startsWith("Windows") ? "Windows" : os) + " " + arch) {
            case "Linux amd64" -> "linux-x64";
            case "Linux aarch64" -> "linux-arm64";
            case "Mac OS X aarch64" -> "osx-arm64";
            case "Windows amd64" -> "win-x64";
            default -> null;
        };
        try (var packaged = platform == null
                ? null : Native.class.getResourceAsStream("native/" + platform + "/" + file)) {
            if (packaged == null) {
                throw new UnsatisfiedLinkError("No packaged workclock_ffi for " + os + " " + arch
                    + "; build it and name the file in -Dworkclock.library");
            }
            // A new directory with a random name, private to this user, so nobody can plant the file.
            var directory = Files.createTempDirectory("workclock-").toAbsolutePath();
            var library = directory.resolve(file);
            try {
                Files.copy(packaged, library);
                System.load(library.toString());
            } finally {
                // shortcut: Windows cannot delete a loaded DLL, so each run leaves one copy in the
                // temp directory; clean old copies at startup if that becomes a problem.
                library.toFile().delete();
                directory.toFile().delete();
            }
        } catch (IOException error) {
            throw new UncheckedIOException("Cannot extract workclock_ffi", error);
        }
    }

    static MemorySegment newSchedule(String json) {
        var bytes = json.getBytes(StandardCharsets.UTF_8);
        try (var arena = Arena.ofConfined()) {
            var data = arena.allocateFrom(ValueLayout.JAVA_BYTE, bytes);
            var out = arena.allocate(ValueLayout.ADDRESS);
            var result = (MemorySegment) SCHEDULE_NEW.invokeExact(data, (long) bytes.length, out);
            var schedule = out.get(ValueLayout.ADDRESS, 0);
            try {
                read(result);
            } catch (Throwable error) {
                free(schedule);
                throw error;
            }
            return schedule;
        } catch (Throwable error) {
            throw unchecked(error);
        }
    }

    /** A null segment is only valid for expand_holidays. */
    static Map<?, ?> request(MemorySegment schedule, String request) {
        var bytes = request.getBytes(StandardCharsets.UTF_8);
        try (var arena = Arena.ofConfined()) {
            var data = arena.allocateFrom(ValueLayout.JAVA_BYTE, bytes);
            return read((MemorySegment) CALL.invokeExact(schedule, data, (long) bytes.length));
        } catch (Throwable error) {
            throw unchecked(error);
        }
    }

    static void free(MemorySegment schedule) {
        try {
            SCHEDULE_FREE.invokeExact(schedule);
        } catch (Throwable error) {
            throw unchecked(error);
        }
    }

    private static Map<?, ?> read(MemorySegment result) throws Throwable {
        if (result.address() == 0) {
            throw new WorkclockException.InternalError();
        }
        try {
            var response = (Map<?, ?>) Json.parse(result.reinterpret(Long.MAX_VALUE).getString(0));
            if (response.get("error") instanceof String code) {
                throw WorkclockException.fromCode(code);
            }
            return response;
        } finally {
            BUFFER_FREE.invokeExact(result);
        }
    }

    private static MethodHandle handle(String name, FunctionDescriptor descriptor) {
        var symbol = SymbolLookup.loaderLookup().find(name)
            .orElseThrow(() -> new UnsatisfiedLinkError("workclock_ffi has no " + name));
        return Linker.nativeLinker().downcallHandle(symbol, descriptor);
    }

    // invokeExact declares Throwable; the calls themselves only raise unchecked exceptions.
    private static RuntimeException unchecked(Throwable error) {
        if (error instanceof RuntimeException exception) {
            return exception;
        }
        if (error instanceof Error fatal) {
            throw fatal;
        }
        return new IllegalStateException(error);
    }
}
