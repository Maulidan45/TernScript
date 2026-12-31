# Tenant workspace reference app

A native HTTPS developer reference with an authenticated user-specific private
draft and bounded synthetic usage counter. Server-side principal always controls
the SQL owner; JSON claimedOwner and URL record identifier cannot select a tenant.
TernDB SQLite with prepared queries, exact scopes and separate bearer tokens.
Local synthetic test only; does not certify internet-facing deployments,
user provisioning, credentials at arbitrary sites, or public embedded UI.
