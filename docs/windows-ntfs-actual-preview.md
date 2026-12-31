# Actual Windows NTFS read-only preview validation

Dana ran the isolated cross-linked Windows x64 `file.exe` with the
PowerShell harness on an actual Windows computer, PowerShell 7.7.1, on
29 December 2026 at 21:37 WIB. Screenshot showed exactly:

```
PASS 10 actual NTFS filesystem checks
```

The first attempt was blocked by downloaded-script signing policy. Dana
unblocked only this test script. The next run reached line 70, after the
first 8 executable checks, but the original harness `Set-Acl` on an existing
Get-Acl object required `SeSecurityPrivilege`. Switching the final inherited
ACL fixture to `icacls /inheritancelevel:e` (DACL-only), checking exit status
and AreAccessRulesProtected, fixed the harness; the executable was unchanged.
The successful run verifies exact Unicode output, absent/wrong permission,
hardlink/junction denial, invalid UTF-8/NUL/oversize denial, inherited ACL
denial and restored private ACL read. All input and cleanup names were
random isolated temporary test files, no admin, no existing user files.

This is direct actual Windows evidence for the staged read-only NTFS
subset, not full Windows OS parity, independent security certification or
proof of race resistance. The existing alpha.60 release still rejects the
Windows filesystem capability; integration requires adversarial race tests
and review of the held-handle and identity guarantees.

## Actual writer exclusion and directory/junction switching

29 December 2026, 21:46 WIB: Dana's second actual Windows run reported:

```
PASS writer exclusion and 48 actual access attempts; allowed=18 denied=30 swaps=30; no other fixture data exposed
```

The same executable rejected a pre-existing conflicting writable handle,
then accepted the restored private fixture. During 48 process accesses
concurrent isolated directory/junction replacements completed 30 times,
18 accesses returned the exact granted fixture and 30 failed closed with
exit 77 and no stdout. The alternate synthetic marker never appeared.
This is finite actual Windows evidence, not a proof against all races or
same-user/kernel/admin adversaries. Compiler and runtime integration must
preserve the tested code, and separate review remains required.
