# Next milestone: isolated production Firestore transport design

This is a plan, not implemented or verified production access in alpha.47.

Official references:
- https://firebase.google.com/docs/firestore/use-rest-api
- https://firebase.google.com/docs/emulator-suite/connect_firestore
- https://cloud.google.com/firestore/docs/reference/rest/v1/projects.databases.documents

Explicit modes must remain separate:
1. `firestore_open` currently means local demo-only emulator, no live
   fallback and the emulator owner header (never production).
2. A separate future cloud open capability and exact project grant.
   Fixed HTTPS firestore.googleapis.com endpoint, validated project,
   default database, no operator URL override, no proxy/redirect/netrc,
   strict TLS peer and hostname checks, explicit auth mode.
   Firebase user ID token is evaluated by Security Rules. Google OAuth
   access token for service-account/IAM authorization bypasses Rules;
   backend application must independently check each user's authorization.
   Do not treat token types interchangeably or assume an OAuth service
   identity enforces client rules.
3. Explicit protected single-link 0600 token file in canonical private
   0700 directory, no token in source, command line, logs or ambient
   ADC, no auth file modification. Reject placeholder owner and control
   characters/header injection. OAuth/ID-token issuance, refresh and
   expiry are operator responsibilities at this stage; deny ambiguous
   auth type/missing target. Separate write manifest/operator grant.
4. Reuse strict JSON shape/Int64/expected resource and bounded transport.
   No write retry, duplicate-safe create, generic errors. Production
   TLS and auth header behavior can be verified against a controlled
   local HTTPS fixture with synthetic tokens and test-only endpoint
   mapping (never runtime production endpoint overrides). Real Firestore
   authorization and behavior require an explicitly authorized live
   test project; do not create or mutate one without the user's approval.
5. Emulator differences: compound indexes, transaction behavior and
   some limits are not production-faithful. Avoid production-ready
   claims until real tests and remaining 1.0 gates are satisfied.
