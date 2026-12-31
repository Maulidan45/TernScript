"""Apply an explicit protected owner-only file ACL to synthetic CI fixtures."""
import os, subprocess
def private_acl(path):
    env = os.environ | {"TERN_ACL_FIXTURE": str(path)}
    script = r"""
$ErrorActionPreference='Stop'
$p=$env:TERN_ACL_FIXTURE
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
$acl=[Security.AccessControl.FileSecurity]::new()
$acl.SetOwner($sid)
$acl.SetAccessRuleProtection($true,$false)
$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','Allow'))
Set-Acl -LiteralPath $p -AclObject $acl
"""
    r=subprocess.run(["pwsh.exe","-NoProfile","-NonInteractive","-Command",script],env=env,capture_output=True,text=True,timeout=15)
    assert r.returncode==0,(r.stdout,r.stderr)

def private_dir_acl(path):
    env = os.environ | {"TERN_ACL_FIXTURE": str(path)}
    script = r"""
$ErrorActionPreference='Stop'
$p=$env:TERN_ACL_FIXTURE
$sid=[Security.Principal.WindowsIdentity]::GetCurrent().User
$acl=[Security.AccessControl.DirectorySecurity]::new()
$acl.SetOwner($sid)
$acl.SetAccessRuleProtection($true,$false)
$acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid,'FullControl','ContainerInherit,ObjectInherit','None','Allow'))
Set-Acl -LiteralPath $p -AclObject $acl
"""
    r=subprocess.run(["pwsh.exe","-NoProfile","-NonInteractive","-Command",script],env=env,capture_output=True,text=True,timeout=15)
    assert r.returncode==0,(r.stdout,r.stderr)
