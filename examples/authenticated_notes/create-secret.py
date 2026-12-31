"""Create a fresh random bearer in a new private directory; never print it."""
import os, pathlib, secrets, sys
path=pathlib.Path(sys.argv[1]).resolve()
path.parent.mkdir(mode=0o700,parents=True,exist_ok=True)
if path.parent.stat().st_mode & 0o777 != 0o700:
    raise SystemExit("Secret parent must be private mode 0700")
fd=os.open(path,os.O_WRONLY|os.O_CREAT|os.O_EXCL|os.O_NOFOLLOW,0o600)
with os.fdopen(fd,"w") as f:
    f.write(secrets.token_hex(32)+"\n")
print("Created private bearer file:",path)
