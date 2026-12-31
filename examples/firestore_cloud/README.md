# TernDB Firestore cloud HTTPS transport (alpha.48)

**Cloud-client implementation; not live Google service validation.**
This example builds natively, but run only after you have an explicitly
authorized Google Cloud / Firebase test project and an appropriate
short-lived access token. The example project is a placeholder. No
Firebase account is accessed by the compiler or test suite.

```tern
use std.db

db.firestore_cloud_open("your-project-id", "firebase_id")
print(db.firestore_cloud_get_int("scores", "probe"))
print(db.firestore_cloud_exists("scores", "missing"))
```

Set the exact authorized project ID (6–30 lowercase ASCII letters/digits/
hyphens, starts with a letter, not a demo-* project) in both source and
`ternscript.toml`, and the matching mode:

- **firebase_id**: Firebase Authentication ID token for an application
  user. Firestore Security Rules apply. JWT metadata (project audience/issuer, algorithm, time, subject) is
  checked locally without trusting claims; the Google service must validate signature/claims/expiry.
- **iam_oauth**: Google OAuth 2.0 access token for an authorized IAM
  identity (e.g., restricted service account). IAM authorizes requests;
  Security Rules do not apply. Server-side code must independently
  enforce individual app-user authorization. OAuth token type and scope
  are validated by the service. A recognizably Firebase ID JWT is refused
  in IAM mode; opaque tokens cannot be identified locally.

Use the corresponding `database_firestore_cloud_auth` manifest string
and explicit runtime variables. Do not paste tokens into TernScript
source or chat, shell command arguments, or raw environment variables.
Provision a private 0700 directory and regular 0600 single-link token
file owned by the execution user via your authorized credential workflow.
The file contains one short-lived token and optionally one final newline.

```bash
export TERN_FIRESTORE_CLOUD=1
export TERN_ALLOW_FIRESTORE_CLOUD=your-project-id
export TERN_FIRESTORE_CLOUD_AUTH=firebase_id
export TERN_FIRESTORE_TOKEN_FILE=/absolute/private/token
ternscript run examples/firestore_cloud/main.tern
```

Open validates configuration and token format/permissions without
connecting. Each actual read/insert rereads the token file, so the
operator can rotate an expired token by safely replacing the protected
file. App does not generate/refresh credentials, verify token signature
locally, use ambient ADC or accept arbitrary endpoint. The exact
production endpoint is fixed to HTTPS firestore.googleapis.com, actual
system CA / hostname verification with TLS 1.2 or higher, proxy,
netrc and redirect disabled. The separate local demo emulator API
cannot be mixed in the same program or used as fallback. No `owner`
emulator token allowed in cloud mode.

Supported operations and strict exact signed64 record shape are the
same as the local emulator profile; create-only write see
[cloud insert](../firestore_cloud_write). Any 401/403, incorrect resource,
invalid integer, transport error or unexpected result fails generically;
a valid 404 returns missing for exists, not a successful read.
No implicit request retry; a lost reply after a write may mean the
server already committed. No generalized queries/update/delete yet.
1-second connect and 3-second total transfer limit, 8 KiB body / 16 KiB
headers, strict JSON. Rust-side credential/header buffers zeroized;
system libcurl internal copies are freed but not claimed zeroized.

Optional system libcurl 8.14.1 (Linux x86-64) is loaded lazily. Actual
local HTTPS fixture uses generated CA and synthetic tokens, verifies
TLS host/CA, two TLS versions, response and auth mode safety. The test
mapping is compiled only into Rust tests, not native apps. Production
Google service and actual Rules/IAM enforcement remain unverified until
an authorized live test project is provided.

References:
- https://firebase.google.com/docs/firestore/use-rest-api
- https://firebase.google.com/docs/emulator-suite/connect_firestore
