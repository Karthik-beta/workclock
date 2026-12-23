// SPDX-FileCopyrightText: 2026 Karthik P
// SPDX-License-Identifier: MIT

using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;

namespace Workclock;

internal sealed class ScheduleHandle : SafeHandle
{
    public ScheduleHandle()
        : base(IntPtr.Zero, ownsHandle: true)
    {
    }

    public override bool IsInvalid => handle == IntPtr.Zero;

    protected override bool ReleaseHandle()
    {
        Native.ScheduleFree(handle);
        return true;
    }
}

internal static partial class Native
{
    private const string Library = "workclock_ffi";

    private static readonly Lazy<bool> Abi = new(() =>
    {
        var version = AbiVersion();
        return version == 1
            ? true
            : throw new NotSupportedException($"workclock_ffi has ABI version {version}; expected 1");
    });

    public static ScheduleHandle NewSchedule(string json)
    {
        _ = Abi.Value;
        var data = Encoding.UTF8.GetBytes(json);
        var result = ScheduleNew(data, (nuint)data.Length, out var handle);
        try
        {
            Read(result);
            return handle;
        }
        catch
        {
            handle.Dispose();
            throw;
        }
    }

    // A null handle is only valid for expand_holidays.
    public static JsonElement Request(ScheduleHandle? handle, string request)
    {
        _ = Abi.Value;
        var data = Encoding.UTF8.GetBytes(request);
        return Read(handle is null
            ? Call(IntPtr.Zero, data, (nuint)data.Length)
            : Call(handle, data, (nuint)data.Length));
    }

    private static JsonElement Read(IntPtr result)
    {
        if (result == IntPtr.Zero)
        {
            throw new InternalErrorException();
        }

        try
        {
            using var document = JsonDocument.Parse(Marshal.PtrToStringUTF8(result)!);
            return document.RootElement.TryGetProperty("error", out var error)
                ? throw WorkclockException.FromCode(error.GetString()!)
                : document.RootElement.Clone();
        }
        finally
        {
            BufferFree(result);
        }
    }

    [LibraryImport(Library, EntryPoint = "workclock_abi_version")]
    private static partial uint AbiVersion();

    [LibraryImport(Library, EntryPoint = "workclock_schedule_new")]
    private static partial IntPtr ScheduleNew(byte[] data, nuint len, out ScheduleHandle handle);

    [LibraryImport(Library, EntryPoint = "workclock_call")]
    private static partial IntPtr Call(ScheduleHandle handle, byte[] data, nuint len);

    [LibraryImport(Library, EntryPoint = "workclock_call")]
    private static partial IntPtr Call(IntPtr handle, byte[] data, nuint len);

    [LibraryImport(Library, EntryPoint = "workclock_schedule_free")]
    internal static partial void ScheduleFree(IntPtr handle);

    [LibraryImport(Library, EntryPoint = "workclock_buffer_free")]
    private static partial void BufferFree(IntPtr buffer);
}
