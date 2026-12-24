# Security Policy

Provider and bot secrets stay on the server. The desktop client shows only redacted diagnostics and owner-scoped data from the Management API.

## Secrets

- Exchange and provider secrets are never sent to the client.
- Diagnostics are redacted before they reach the client.
- The client holds only the local API token from the environment.

## Transport

- The Management API binds to loopback only.
- Every request carries a bearer credential.

## Reporting

Report security problems to the project maintainers before public disclosure.
