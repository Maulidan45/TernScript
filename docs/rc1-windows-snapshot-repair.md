# Physical Windows RC.1 snapshot repair
Date: 2026-12-31. Scoped engineering verification, not public production certification.

## Failure and repair
The original RC.1 compiler from commit `2031c778ae2632c69f60252ed6054bc6e07238a5` compiled and executed native Hello World on an actual Windows x64 computer. Full-stack startup succeeded, but some POST requests failed when the native backend refused an NTFS snapshot commit (TERN-R0301). Diagnostics isolated a case in which the rename reported success yet the expected destination name was absent after close. Earlier retry-only and full file-ID variants did not resolve it.

The repaired runtime:
- uses the volume and complete 128-bit file identity from FileIdInfo, and exact expected identity revalidation;
- uses a pinned directory handle, a bounded fully initialized UTF-16 rename buffer, and a canonical absolute path fallback only when the directory-relative operation returns invalid parameter and the source name and previous identity still match;
- verifies the open handle's normalized destination before acknowledging publication, then verifies the final name resolves to the same file after closing;
- retries only bounded transient contention without widening ACLs, accepting a replacement identity, deleting a final entry after ambiguity, or reporting unverified success.

The actual Windows environment used the verified canonical path fallback (relative operation unsupported). The exact initiating condition of the old intermittent failure was not established beyond the missing destination evidence. The implementation intentionally fails closed on unverified state.

## Actual evidence
- Windows x64, PowerShell 7.7.1; LLVM-mingw 19.1.7, WASI SDK 26 / LLVM 20.1.8, Node.js 26.12.1, Python 3.12.10.
- Original RC.1 CLI executable SHA-256: `34d74d64341d153da28e45ce3bd47bb7589a03f1ef070e7a9c0a72918abc5e3a`.
- Candidate v3 compact Windows runtime static archive SHA-256: `edccf0e473bfd2a51bc0189df35a373808d1a67873988a00d9d8498625f67476`. Built locally from the exact RC.1 source plus the two runtime source changes, pinned Rust 1.89.0 and signed Debian MinGW GCC 14-posix packages. Candidate archive was explicitly supplied to the existing CLI, not installed over it.
- Eight actual local Windows full-stack repetitions passed 27 checks each (216 checks); path lengths were varied and included a space. Actual compiled Wasm saved and read Unicode text through the local native API, and the store persisted across restart. Negative private-directory and cleanup assertions remained enabled.
- The targeted regression deliberately held an owner-controlled read handle without delete sharing. Three replacements returned Win32 error 5, then the bounded retry succeeded after the handle was released; each readback was exact. Deliberately replacing the prior file with a byte-identical new object was refused, and both synthetic files remained unchanged. That final expected TERN-R0301 denial is success for the security regression, not an unexpected failure.
- Local Linux workspace tests, exact v3 runtime source: 257 passed, 0 failed, 1 ignored. No tests ran on GitHub for this repair.
- The initial extra test script sent an invalid JSON string instead of the required text object. It was corrected without modifying the product/runtime or relaxing assertions. The targeted regression is retained in `tests/test_windows_snapshot_contention_rc1.py`.

This verifies the scoped native Windows reference workflow and repair. It does not establish crash/power-loss durability, a one-hour stress run of this revised source tree, internet-scale load, every connector on physical Windows, or independent security certification. The prior frozen Linux one-hour stress is evidence for the preceding exact commit, not this updated source.
