---
status: superseded in part by ADR-0003 (backend vendor); admin-created accounts still apply
---

# Third-party BaaS with manually created accounts

Shared data (Places, Nominations, Lunches, Votes and each team member's dietary Restrictions) lives in a third-party Backend-as-a-Service, chosen for build speed over a company-hosted backend. Self sign-up is disabled and an admin creates every account by hand. Database rules require a signed-in user, and a member can edit only their own Restrictions. Without this, the access key shipped inside the app would expose every teammate's dietary data, which is personal health information.

## Consequences

- The company policy says no employee PII goes to external services, and this choice puts dietary Restrictions with an outside vendor. It needs sign-off from the policy owner before real data goes in.
- One person acts as admin: creating accounts for joiners, removing leavers, resetting passwords.
- Each member signs in once per laptop; the tray app keeps the session.
